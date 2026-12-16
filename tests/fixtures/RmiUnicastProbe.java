import java.rmi.NoSuchObjectException;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.rmi.server.ExportException;
import java.rmi.server.RemoteObject;
import java.rmi.server.UnicastRemoteObject;

public class RmiUnicastProbe {
    public interface Echo extends Remote {
        int number() throws RemoteException;
    }

    public interface Missing extends Remote {
        void broken();
    }
    public interface LocalParent {
        String inherited(int value);
    }
    public interface Inherited extends LocalParent, Remote {}
    public interface Narrow extends Remote {
        void narrow() throws NoSuchObjectException;
    }
    public interface WithDefault extends Remote {
        default int localDefault() { return 1; }
    }
    public interface WithStatic extends Remote {
        static void localStatic() {}
    }
    public static final class Bad implements Missing {
        public void broken() {}
    }
    public static final class BadInherited implements Inherited {
        public String inherited(int value) { return ""; }
    }
    public static final class BadNarrow implements Narrow {
        public void narrow() {}
    }
    public static final class BadDefault implements WithDefault {}
    public static final class BadStatic implements WithStatic {}
    public interface Broad extends Remote {
        int read() throws IllegalStateException, java.io.IOException;
        void write() throws Exception;
        void ping() throws Throwable;
    }
    public static final class Valid implements Broad {
        public int read() { return 123; }
        public void write() {}
        public void ping() {}
    }

    static void rejected(Remote server) throws Exception {
        try {
            UnicastRemoteObject.exportObject(server, 0);
            UnicastRemoteObject.unexportObject(server, true);
            throw new AssertionError("invalid interface was exported");
        } catch (ExportException ex) {
            System.out.println(ex.getCause() instanceof IllegalArgumentException);
            System.out.println(ex.getCause().getMessage());
        }
        missing(server);
    }

    public static final class Plain implements Echo {
        private final int id;
        Plain(int id) { this.id = id; }
        public int number() { return id; }
        public boolean equals(Object other) { return other instanceof Plain; }
        public int hashCode() { return 1; }
    }

    public static final class Automatic extends UnicastRemoteObject implements Echo {
        Automatic() throws RemoteException { super(0); }
        public int number() { return 42; }
    }

    static void missing(Remote r) throws RemoteException {
        try {
            RemoteObject.toStub(r);
            throw new AssertionError("unexpected export");
        } catch (NoSuchObjectException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        rejected(new Bad());
        rejected(new BadInherited());
        rejected(new BadNarrow());
        rejected(new BadDefault());
        rejected(new BadStatic());
        Valid valid = new Valid();
        Broad broad = (Broad) UnicastRemoteObject.exportObject(valid, 0);
        try {
            System.out.println(broad.read());
        } finally {
            UnicastRemoteObject.unexportObject(valid, true);
        }
        Plain a = new Plain(7), b = new Plain(8);
        missing(a);
        Remote stub = UnicastRemoteObject.exportObject(a, 0);
        try {
            System.out.println(RemoteObject.toStub(a) == stub);
            System.out.println(((Echo) stub).number());
            try {
                UnicastRemoteObject.exportObject(a, 0);
                throw new AssertionError("duplicate export");
            } catch (ExportException e) {
                System.out.println(e.getMessage());
            }
            missing(b);
            UnicastRemoteObject.exportObject(b, 0, null, null);
            try {
                System.out.println(((Echo) RemoteObject.toStub(b)).number());
            } finally {
                // OpenJDK can still be draining the call after the client returns.
                System.out.println(UnicastRemoteObject.unexportObject(b, true));
            }
            missing(b);
        } finally {
            System.out.println(UnicastRemoteObject.unexportObject(a, true));
        }
        missing(a);
        try {
            UnicastRemoteObject.unexportObject(a, true);
            throw new AssertionError("unexpected unexport");
        } catch (NoSuchObjectException e) {
            System.out.println(e.getMessage());
        }
        Plain idle = new Plain(9);
        UnicastRemoteObject.exportObject(idle, 0);
        boolean removed = false;
        try {
            removed = UnicastRemoteObject.unexportObject(idle, false);
            System.out.println(removed);
        } finally {
            if (!removed) UnicastRemoteObject.unexportObject(idle, true);
        }
        missing(idle);
        Automatic auto = new Automatic();
        try {
            System.out.println(((Echo) RemoteObject.toStub(auto)).number());
        } finally {
            System.out.println(UnicastRemoteObject.unexportObject(auto, true));
        }
    }
}
