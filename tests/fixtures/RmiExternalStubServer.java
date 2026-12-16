import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.UnicastRemoteObject;

public class RmiExternalStubServer {
    private static final RmiStaticStubProbe.Base service = new RmiStaticStubProbe.Base();

    public static void main(String[] args) throws Exception {
        RmiListServer sockets = new RmiListServer();
        Registry registry = LocateRegistry.createRegistry(0, null, sockets);
        registry.bind("calc", UnicastRemoteObject.exportObject(service, 0, null, new RmiListServer()));
        System.out.println(sockets.port);
        System.out.flush();
        // The driver stops this process after all variants and Java releases.
        Thread.sleep(900000);
    }
}
