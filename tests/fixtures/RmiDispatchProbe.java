import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.rmi.NoSuchObjectException;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.rmi.ServerException;
import java.rmi.UnmarshalException;
import java.rmi.server.RemoteObjectInvocationHandler;
import java.rmi.server.RemoteRef;
import java.rmi.server.UnicastRemoteObject;

public class RmiDispatchProbe {
    public interface Base extends Remote {
        int offset(int value) throws RemoteException;
    }
    public interface Arithmetic extends Base {
        int scale(int value) throws RemoteException;
        long scale(long value) throws RemoteException;
    }
    public static class Service implements Arithmetic {
        int calls;
        public int scale(int value) { calls++; return value * 2; }
        public long scale(long value) { calls++; return value * 3; }
        public int offset(int value) { calls++; return value + 100; }
        public int privateOnly(int value) { throw new AssertionError("local method"); }
    }

    // SHA-1 of the writeUTF record, first eight bytes in little-endian order.
    static final long SCALE_INT = -1385940647286006156L;
    static final long SCALE_LONG = -7020356821499468167L;
    static final long OFFSET = 4824803289212592777L;
    static final long LOCAL = 5021516635204189279L;

    public static void main(String[] args) throws Exception {
        Service service = new Service();
        Arithmetic stub = (Arithmetic) UnicastRemoteObject.exportObject(service, 0);
        Method scale = Arithmetic.class.getMethod("scale", int.class);
        RemoteRef ref = ((RemoteObjectInvocationHandler) Proxy.getInvocationHandler(stub)).getRef();
        try {
            System.out.println(stub.scale(5));
            System.out.println(stub.scale(5L));
            System.out.println(stub.offset(5));
            System.out.println(ref.invoke(stub, scale, new Object[]{7}, SCALE_INT));
            Method wide = Arithmetic.class.getMethod("scale", long.class);
            System.out.println(ref.invoke(stub, wide, new Object[]{7L}, SCALE_LONG));
            // Both operations have the same wire signature. The hash selects the target.
            System.out.println(ref.invoke(stub, scale, new Object[]{7}, OFFSET));
            for (long unknown : new long[]{0L, LOCAL}) {
                try {
                    ref.invoke(stub, scale, new Object[]{7}, unknown);
                    throw new AssertionError("unknown operation executed");
                } catch (ServerException ex) {
                    System.out.println(ex.getCause() instanceof UnmarshalException);
                    System.out.println(ex.getCause().getMessage());
                }
            }
            System.out.println(service.calls);
            System.out.println(stub.scale(9));
        } finally {
            UnicastRemoteObject.unexportObject(service, true);
        }
        try {
            ref.invoke(stub, scale, new Object[]{7}, SCALE_INT);
            throw new AssertionError("revoked reference");
        } catch (NoSuchObjectException expected) {
            System.out.println("revoked");
        }
    }
}
