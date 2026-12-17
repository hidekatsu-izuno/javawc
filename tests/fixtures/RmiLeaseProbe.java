import java.rmi.Remote;
import java.rmi.RemoteException;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;

public class RmiLeaseProbe {
    public static final class Route implements java.rmi.server.RMIClientSocketFactory,
            java.io.Serializable {
        private static final long serialVersionUID = 1L;
        static boolean connected;
        static boolean capture;
        static java.net.Socket initial;

        public java.net.Socket createSocket(String host, int port) throws java.io.IOException {
            if (!"127.0.0.2".equals(host)) throw new java.io.IOException("wrong advertised host");
            connected = true;
            java.net.Socket socket = new java.net.Socket("127.0.0.1", port);
            if (capture) {
                capture = false;
                initial = socket;
            }
            return socket;
        }
        public boolean equals(Object other) { return other instanceof Route; }
        public int hashCode() { return 42; }
    }

    public interface Service extends Remote {
        Service[] children() throws RemoteException;
        boolean released() throws RemoteException;
    }

    public static void main(String[] args) throws Exception {
        if (args[2].startsWith("TLS")) {
            javax.net.ssl.SSLContext.setDefault(SslRmiHandshakeProbe.context("client", false));
            System.setProperty("javax.rmi.ssl.client.enabledProtocols", args[2]);
        }
        Registry registry = LocateRegistry.getRegistry("127.0.0.1", Integer.parseInt(args[0]));
        useReferences(registry, args[1], "route".equals(args[2]));
        if ("clean".equals(args[1])) {
            // Keep the client process running while the last proxy is collected.
            for (int i = 0; i < 15; i++) {
                System.gc();
                Thread.sleep(100);
            }
            System.out.println("collected");
        }
    }

    private static void useReferences(Registry registry, String mode, boolean routed) throws Exception {
        Route.capture = "reconnect".equals(mode);
        Service first = (Service) registry.lookup("service");
        if (routed && !Route.connected) throw new AssertionError("no DGC connection during lookup");
        if ("reconnect".equals(mode)) {
            // Interrupt the initial dirty connection. Call the same stub after
            // the failed half-life renewal, before the original lease expires.
            Route.initial.close();
            Thread.sleep(2800);
            if (first.released()) throw new AssertionError("released before retry");
            Service[] children = first.children();
            // Both the initial 4 s lease and a single replacement would
            // expire during this interval without continued renewals.
            Thread.sleep(5500);
            if (first.released() || children[0].released())
                throw new AssertionError("lease lost after disconnect");
            System.out.println("reconnected");
            return;
        }
        Service second = (Service) registry.lookup("service");
        if (!first.equals(second)) throw new AssertionError("different endpoints");
        System.out.println("initial=" + first.released());
        Service[] children = first.children();
        if (children[0] != children[1]) throw new AssertionError("lost shared stub");
        // In clean mode no method is invoked on this returned service.
        if ("clean".equals(mode)) return;
        Thread.sleep(3600);
        if (children[0].released() || second.released() || first.released()) throw new AssertionError("premature release");
        System.out.println("renewed");
    }
}
