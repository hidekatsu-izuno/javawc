import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.UnicastRemoteObject;
import java.rmi.server.Unreferenced;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

public class RmiLeaseServer implements RmiLeaseProbe.Service, Unreferenced {
    private static RmiLeaseServer service = new RmiLeaseServer();
    private static final java.lang.ref.WeakReference<RmiLeaseServer> lookedUp =
            new java.lang.ref.WeakReference<>(service);
    private final CountDownLatch released = new CountDownLatch(1);
    private final CountDownLatch called = new CountDownLatch(1);

    private static final CountDownLatch childReleased = new CountDownLatch(1);
    private static RmiLeaseServer child = new RmiLeaseServer();
    private static final java.lang.ref.WeakReference<RmiLeaseServer> returned =
            new java.lang.ref.WeakReference<>(child);

    public RmiLeaseProbe.Service[] children() {
        RmiLeaseProbe.Service[] result = {child, child};
        child = null;
        return result;
    }

    public void unreferenced() {
        released.countDown();
        if (this != service) childReleased.countDown();
    }
    public boolean released() {
        called.countDown();
        return released.getCount() == 0;
    }

    public static void main(String[] args) throws Exception {
        RmiListServer listener = new RmiListServer();
        Registry registry = LocateRegistry.createRegistry(0, null, listener);
        java.rmi.server.RMIClientSocketFactory client = null;
        java.rmi.server.RMIServerSocketFactory server = new RmiListServer();
        if ("route".equals(args[0])) {
            client = new RmiLeaseProbe.Route();
        } else if (!"tcp".equals(args[0])) {
            javax.net.ssl.SSLContext context = SslRmiHandshakeProbe.context("server", false);
            client = new javax.rmi.ssl.SslRMIClientSocketFactory();
            server = port -> {
                javax.net.ssl.SSLServerSocket socket = (javax.net.ssl.SSLServerSocket)
                    context.getServerSocketFactory().createServerSocket(
                        port, 50, java.net.InetAddress.getByName("127.0.0.1"));
                socket.setEnabledProtocols(new String[] {args[0]});
                socket.setNeedClientAuth(true);
                return socket;
            };
        }
        registry.bind("service", UnicastRemoteObject.exportObject(service, 0, client, server));
        UnicastRemoteObject.exportObject(child, 0, client, server);
        System.out.println(listener.port);
        System.out.flush();
        try {
            if (!service.called.await(300, TimeUnit.SECONDS)) throw new AssertionError("no call");
            if (!service.released.await(20, TimeUnit.SECONDS)) throw new AssertionError("no DGC notification");
            if (!childReleased.await(5, TimeUnit.SECONDS)) throw new AssertionError("no returned reference lease");
            registry.unbind("service");
            service = null;
            // Without a DGCAck the JRMP result stream retains the implementation
            // until its acknowledgement timeout, even after the lease ends.
            for (int i = 0; i < 50 && (returned.get() != null || lookedUp.get() != null); i++) {
                System.gc();
                Thread.sleep(100);
            }
            if (returned.get() != null) throw new AssertionError("result still pinned");
            if (lookedUp.get() != null) throw new AssertionError("registry result still pinned");
            System.out.println("unreferenced");
        } finally {
            RmiLeaseServer pending = returned.get();
            if (pending != null) UnicastRemoteObject.unexportObject(pending, true);
            RmiLeaseServer parent = lookedUp.get();
            if (parent != null) UnicastRemoteObject.unexportObject(parent, true);
            UnicastRemoteObject.unexportObject(registry, true);
        }
    }
}
