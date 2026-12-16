import java.lang.reflect.Proxy;
import java.rmi.NoSuchObjectException;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.rmi.server.RemoteObject;
import java.rmi.server.RemoteObjectInvocationHandler;
import java.rmi.server.UnicastRemoteObject;

public class RmiRevocationProbe {
    public interface Echo extends Remote {
        int sum(int left, int right) throws RemoteException;
        boolean release(boolean force) throws RemoteException;
    }
    public interface Label extends Remote {
        String label() throws RemoteException;
    }
    public interface PrivateApi {
        void internal();
    }
    public static class Base implements Label {
        public String label() { return "base"; }
    }
    public static class Service extends Base implements Echo, PrivateApi {
        public int sum(int left, int right) {
            if (left < 0) throw new IllegalArgumentException("negative");
            return left + right;
        }
        public boolean release(boolean force) throws RemoteException {
            return UnicastRemoteObject.unexportObject(this, force);
        }
        public void internal() { throw new AssertionError(); }
    }
    static void stale(Echo stub) throws Exception {
        try {
            stub.sum(1, 2);
            throw new AssertionError("stale stub still active");
        } catch (NoSuchObjectException expected) {
            System.out.println("revoked");
        }
    }
    public static void main(String[] args) throws Exception {
        Service server = new Service();
        Echo first = (Echo)UnicastRemoteObject.exportObject(server, 0);
        try {
            System.out.println(first != server);
            System.out.println(first == RemoteObject.toStub(server));
            System.out.println(Proxy.isProxyClass(first.getClass()));
            System.out.println(Proxy.getInvocationHandler(first) instanceof RemoteObjectInvocationHandler);
            System.out.println(first instanceof PrivateApi);
            System.out.println(((Label)first).label());
            System.out.println(first.sum(10, 32));
            try { first.sum(-1, 2); } catch (IllegalArgumentException ok) { System.out.println(ok.getMessage()); }
            System.out.println(first.release(false));
            System.out.println(first.release(true));
            stale(first);
            System.out.println(server.sum(3, 4));
            Echo second = (Echo)UnicastRemoteObject.exportObject(server, 0);
            System.out.println(first.equals(second));
            stale(first);
            System.out.println(second.sum(2, 3));
        } finally {
            try { UnicastRemoteObject.unexportObject(server, true); } catch (NoSuchObjectException ignored) {}
        }
    }
}
