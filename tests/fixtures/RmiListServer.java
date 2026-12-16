import java.io.IOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.RMIServerSocketFactory;
import java.util.Arrays;

public class RmiListServer implements RMIServerSocketFactory {
    int port;
    public ServerSocket createServerSocket(int requested) throws IOException {
        ServerSocket socket = new ServerSocket(requested, 50, InetAddress.getByName("127.0.0.1"));
        port = socket.getLocalPort();
        return socket;
    }
    public static void main(String[] args) throws Exception {
        RmiListServer a = new RmiListServer(), b = new RmiListServer();
        Registry registry = LocateRegistry.createRegistry(0, null, a);
        Registry empty = LocateRegistry.createRegistry(0, null, b);
        registry.bind("echo", empty);
        registry.bind("台帳\u0000\ud83d\ude00", empty);
        char[] longName = new char[70000];
        Arrays.fill(longName, 'a');
        registry.bind(new String(longName), empty);
        System.out.println(a.port + " " + b.port);
        System.out.flush();
        Thread.sleep(300000);
    }
}
