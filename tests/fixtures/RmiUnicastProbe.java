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
                System.out.println(UnicastRemoteObject.unexportObject(b, false));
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
        Automatic auto = new Automatic();
        try {
            System.out.println(((Echo) RemoteObject.toStub(auto)).number());
        } finally {
            System.out.println(UnicastRemoteObject.unexportObject(auto, true));
        }
    }
}
