import java.io.IOException;
import java.io.Serializable;
import java.net.Socket;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.RMIClientSocketFactory;

public class RmiFactoryServiceProbe {
    public interface Service extends Remote {
        int twice(int number) throws RemoteException;
        Service echo(Service stub) throws RemoteException;
    }

    public static final class Route implements RMIClientSocketFactory, Serializable {
        private static final long serialVersionUID = 75L;
        private final int timeout;
        private final String label;
        private final String alias;
        static boolean connected;
        static boolean compared;

        public Route(String label, int timeout) {
            this.timeout = timeout;
            this.label = label;
            alias = label;
        }

        public Socket createSocket(String host, int port) throws IOException {
            if (label != alias || !"test-route".equals(label) || timeout != 4500)
                throw new IOException("lost factory state");
            connected = true;
            Socket socket = new Socket(host, port);
            socket.setSoTimeout(timeout);
            return socket;
        }

        public boolean equals(Object other) {
            compared = true;
            return other instanceof Route && label.equals(((Route) other).label)
                && timeout == ((Route) other).timeout;
        }

        public int hashCode() { return label.hashCode() + timeout; }
    }

    public static void main(String[] args) throws Exception {
        Registry registry = LocateRegistry.getRegistry("127.0.0.1", Integer.parseInt(args[0]));
        try {
            registry.lookup("missing");
            throw new AssertionError("accepted unavailable socket factory");
        } catch (java.rmi.UnmarshalException expected) {
            System.out.println(expected.getClass().getName());
        }
        Service stub = (Service) registry.lookup("service");
        System.out.println("first=" + stub.twice(21));
        System.out.println("connected=" + Route.connected);
        Service returned = stub.echo(stub);
        Route.compared = false;
        System.out.println("equal=" + returned.equals(stub));
        System.out.println("compared=" + Route.compared);
        System.out.println("returned=" + returned.twice(-3));
        registry.bind("alias", returned);
        try {
            Service alias = (Service) registry.lookup("alias");
            System.out.println("alias=" + alias.equals(stub) + "/" + alias.twice(5));
            Route.connected = false;
            RmiStaticStubProbe.Calc calc = (RmiStaticStubProbe.Calc) registry.lookup("static");
            System.out.println("static=" + calc.scale(14) + "/" + Route.connected);
            Route.connected = false;
            Registry directory = (Registry) registry.lookup("directory");
            System.out.println("directory=" + directory.list().length + "/" + Route.connected);
            directory.bind("entry", calc);
            try {
                RmiStaticStubProbe.Calc copy = (RmiStaticStubProbe.Calc) directory.lookup("entry");
                System.out.println("copy=" + copy.scale(9) + "/" + copy.equals(calc));
                directory.rebind("entry", stub);
                System.out.println("replaced=" + ((Service) directory.lookup("entry")).twice(7));
                registry.rebind("alias", directory);
                System.out.println("rebound=" + ((Registry) registry.lookup("alias")).list().length);
                Registry created = LocateRegistry.getRegistry("127.0.0.1", Integer.parseInt(args[1]),
                        new Route("test-route", 4500));
                registry.rebind("alias", created);
                Registry restored = (Registry) registry.lookup("alias");
                System.out.println("created=" + ((Service) restored.lookup("entry")).twice(3));
            } finally {
                directory.unbind("entry");
            }
        } finally {
            registry.unbind("alias");
        }
    }
}
