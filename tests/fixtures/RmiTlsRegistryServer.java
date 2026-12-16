import java.io.IOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.RMIServerSocketFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLServerSocket;
import javax.rmi.ssl.SslRMIClientSocketFactory;

public class RmiTlsRegistryServer implements RMIServerSocketFactory {
    private final SSLContext context;
    private int port;
    private static Registry registry, directory;
    private static final Service service = new Service();

    private static final class Service implements RmiTlsRegistryProbe.Calc {
        public int add(int a, int b) { return a + b; }
        public RmiTlsRegistryProbe.Calc echo(RmiTlsRegistryProbe.Calc value) { return value; }
    }

    RmiTlsRegistryServer(SSLContext context) { this.context = context; }

    public ServerSocket createServerSocket(int requested) throws IOException {
        SSLServerSocket listener = (SSLServerSocket) context.getServerSocketFactory()
            .createServerSocket(requested, 50, InetAddress.getByName("127.0.0.1"));
        listener.setNeedClientAuth(true);
        port = listener.getLocalPort();
        return listener;
    }

    public static void main(String[] args) throws Exception {
        RmiTlsRegistryServer server = new RmiTlsRegistryServer(SslRmiHandshakeProbe.context("server", false));
        registry = LocateRegistry.createRegistry(0, new SslRMIClientSocketFactory(), server);
        RmiTlsRegistryServer endpoint = new RmiTlsRegistryServer(server.context);
        registry.bind("calc", java.rmi.server.UnicastRemoteObject.exportObject(
                service, 0, new SslRMIClientSocketFactory(), endpoint));
        if (server.port == endpoint.port) throw new AssertionError("shared endpoint");
        RmiListServer plain = new RmiListServer();
        directory = LocateRegistry.createRegistry(0, null, plain);
        directory.bind("secure", java.rmi.server.RemoteObject.toStub(registry));
        directory.bind("calc", java.rmi.server.RemoteObject.toStub(service));
        System.out.println(server.port + " " + plain.port);
        System.out.flush();
        Thread.sleep(300000);
    }
}
