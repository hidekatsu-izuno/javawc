import java.io.ObjectInputFilter;
import java.rmi.*;
import java.rmi.server.UnicastRemoteObject;

public class RmiCallFilterProbe {
    public interface Echo extends Remote {
        int[] copy(int n, int[] input) throws RemoteException;
        void accept(Object value) throws RemoteException;
    }
    public static class Service implements Echo {
        int calls;
        public void accept(Object value) { calls++; }
        public int[] copy(int n, int[] input) {
            calls++;
            return new int[n];
        }
    }
    public static class Filter implements ObjectInputFilter {
        public Status checkInput(FilterInfo info) {
            if (info.serialClass() != null && java.lang.reflect.Proxy.isProxyClass(info.serialClass())) {
                return Status.REJECTED;
            }
            return info.arrayLength() > 2 ? Status.REJECTED : Status.UNDECIDED;
        }
    }
    public static void main(String[] args) throws Exception {
        Service server = new Service();
        Echo stub = (Echo) UnicastRemoteObject.exportObject(server, 0, new Filter());
        try {
            System.out.println(stub.copy(4, new int[2]).length);
            try { stub.copy(1, new int[3]); }
            catch (ServerException ex) {
                System.out.println(ex.getCause() instanceof UnmarshalException);
                System.out.println(ex.getCause().getCause() instanceof java.io.InvalidClassException);
            }
            try { stub.accept(server); }
            catch (ServerException ex) {
                System.out.println(ex.getCause() instanceof UnmarshalException);
                System.out.println(ex.getCause().getCause() instanceof java.io.InvalidClassException);
            }
            try { stub.accept(new Object[] {stub}); }
            catch (ServerException ex) {
                System.out.println(ex.getCause() instanceof UnmarshalException);
                System.out.println(ex.getCause().getCause() instanceof java.io.InvalidClassException);
            }
            System.out.println(server.calls);
            System.out.println(stub.copy(1, new int[1]).length);
        } finally {
            UnicastRemoteObject.unexportObject(server, true);
        }
    }
}
