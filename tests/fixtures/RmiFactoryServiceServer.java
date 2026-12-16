import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.UnicastRemoteObject;

public class RmiFactoryServiceServer implements RmiFactoryServiceProbe.Service {
    private static final RmiFactoryServiceServer target = new RmiFactoryServiceServer();
    private static final RmiFactoryServiceServer missing = new RmiFactoryServiceServer();
    private static final RmiStaticStubProbe.Base calc = new RmiStaticStubProbe.Base();
    private static Registry directory;
    // This class is deliberately absent from the client archive.
    public static final class ServerOnly implements java.rmi.server.RMIClientSocketFactory, java.io.Serializable {
        private static final long serialVersionUID = 51L;
        public java.net.Socket createSocket(String host, int port) throws java.io.IOException {
            return new java.net.Socket(host, port);
        }
    }

    public int twice(int n) { return n * 2; }
    public RmiFactoryServiceProbe.Service echo(RmiFactoryServiceProbe.Service stub) { return stub; }

    public static void main(String[] args) throws Exception {
        RmiListServer sockets = new RmiListServer();
        Registry registry = LocateRegistry.createRegistry(0, null, sockets);
        registry.bind("service", UnicastRemoteObject.exportObject(target, 0,
                new RmiFactoryServiceProbe.Route("test-route", 4500), new RmiListServer()));
        registry.bind("missing", UnicastRemoteObject.exportObject(missing, 0,
                new ServerOnly(), new RmiListServer()));
        RmiFactoryServiceProbe.Route route = new RmiFactoryServiceProbe.Route("test-route", 4500);
        RmiListServer routed = new RmiListServer();
        directory = LocateRegistry.createRegistry(0, route, routed);
        registry.bind("directory", java.rmi.server.RemoteObject.toStub(directory));
        registry.bind("static", UnicastRemoteObject.exportObject(calc, 0, route, new RmiListServer()));
        System.out.println(sockets.port + " " + routed.port);
        System.out.flush();
        Thread.sleep(300000);
    }
}
