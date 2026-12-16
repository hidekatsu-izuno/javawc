import java.rmi.Naming;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.rmi.registry.LocateRegistry;

public class RmiExternalCallProbe {
    public static final class Envelope implements java.io.Serializable {
        private static final long serialVersionUID = 45L;
        Echo target;
        Echo[] repeated;
        int result;
        Envelope(Echo target) {
            this.target = target;
            repeated = new Echo[] {target, null, target};
        }
        boolean matches(Echo value) {
            return target == value && repeated[0] == target && repeated[2] == target && repeated[1] == null;
        }
    }
    public static final class Parcel implements java.io.Serializable {
        private static final long serialVersionUID = 27L;
        int[] numbers = {3, 5, 7};
        Object[] references = {numbers, this};
        String label = "before";
    }
    public static final class Fault extends Exception {
        private static final long serialVersionUID = 42L;
        final int code;
        public Fault(int code) {
            super("bad value", new IllegalStateException("cause"));
            this.code = code;
        }
    }
    public interface Left extends Remote {
        int shared() throws RemoteException;
        String left() throws RemoteException;
    }
    public interface Right extends Remote {
        int shared() throws RemoteException;
        long right(long n) throws RemoteException;
    }
    static void verifyPair(Remote stub) throws RemoteException {
        Class<?>[] interfaces = stub.getClass().getInterfaces();
        System.out.println(interfaces.length + "/" + interfaces[0].getName() + "/" + interfaces[1].getName());
        Left left = (Left) stub;
        Right right = (Right) stub;
        System.out.println(left.left() + "/" + right.right(4000000000L));
        System.out.println(left.shared() + "/" + right.shared());
    }
    public interface Echo extends Remote {
        Envelope relay(Echo callback, Envelope data) throws RemoteException;
        String echo(String text) throws RemoteException;
        int add(int a, int b) throws RemoteException;
        long combine(byte b, char c, short s, int i, long n) throws RemoteException;
        double scale(boolean flip, float f, double d) throws RemoteException;
        void reset() throws RemoteException;
        int[] reverse(int[] data) throws RemoteException;
        Parcel update(Parcel first, int delta, Parcel second) throws RemoteException;
        int fail(int code) throws RemoteException, Fault;
        void reject(Object value) throws RemoteException;
        int count() throws RemoteException;
    }
    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(args[0]);
        Echo stub = (Echo) LocateRegistry.getRegistry("127.0.0.1", port).lookup("service");
        stub.reset();
        System.out.println(stub.add(17, -5));
        System.out.println(stub.combine((byte)-2, 'あ', (short)-300, 5000, 5000000000L));
        System.out.println(stub.scale(true, 1.25f, 4.5));
        System.out.println(stub.echo("こんにちは\u0000\ud83d\ude00"));
        System.out.println(stub.echo(null) == null);
        Echo second = (Echo) Naming.lookup("//127.0.0.1:" + port + "/service");
        System.out.println(stub.equals(second));
        System.out.println(stub.hashCode() == second.hashCode());
        int[] data = {1, 2, -4};
        int[] reversed = second.reverse(data);
        System.out.println("array=" + data[0] + "/" + reversed[0] + "/" + reversed[2]);
        Parcel sent = new Parcel();
        Parcel reply = stub.update(sent, 9, sent);
        System.out.println("parcel=" + sent.label + "/" + reply.label);
        System.out.println(sent.numbers[1] + "/" + reply.numbers[1]);
        System.out.println(reply.references[0] == reply.numbers);
        System.out.println(reply.references[1] == reply);
        try {
            stub.fail(19);
            throw new AssertionError("expected Fault");
        } catch (Fault expected) {
            System.out.println("fault=" + expected.code + "/" + expected.getMessage());
            System.out.println(expected.getCause().getMessage());
            int client = 0, server = 0;
            for (StackTraceElement frame : expected.getStackTrace()) {
                if (frame.getMethodName().equals("main")) client++;
                if (frame.getClassName().equals("RmiCallServer") && frame.getMethodName().equals("fail")) server++;
            }
            System.out.println("frames=" + client + "/" + server);
        }
        try {
            stub.reject(null);
            throw new AssertionError("expected ServerException");
        } catch (java.rmi.ServerException expected) {
            System.out.println(expected.getCause().getClass().getName());
            System.out.println(expected.getCause().getMessage());
        }
        try {
            stub.reject("error");
            throw new AssertionError("expected ServerError");
        } catch (java.rmi.ServerError expected) {
            System.out.println(expected.getCause().getClass().getName());
            System.out.println(expected.getCause().getMessage());
        }
        try {
            stub.reject(new Object());
            throw new AssertionError("expected MarshalException");
        } catch (java.rmi.MarshalException expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        System.out.println(second.count());
        Echo callback = (Echo) Naming.lookup("//127.0.0.1:" + port + "/callback");
        callback.reset();
        Envelope returned = stub.relay(callback, new Envelope(callback));
        System.out.println("relay=" + returned.result + "/" + callback.count());
        System.out.println(returned.matches(returned.target));
        System.out.println(returned.target.equals(callback));
        System.out.println(returned.target.echo("returned"));
        System.out.println(callback.count());
        java.rmi.registry.Registry registry = LocateRegistry.getRegistry("127.0.0.1", port);
        String alias = "//127.0.0.1:" + port + "/alias";
        registry.bind("alias", returned.target);
        try {
            Echo bound = (Echo) Naming.lookup(alias);
            System.out.println(bound.equals(callback));
            System.out.println(bound.echo("bound"));
            try {
                Naming.bind(alias, stub);
                throw new AssertionError("duplicate binding");
            } catch (java.rmi.AlreadyBoundException expected) {
                System.out.println(expected.getMessage());
            }
            Naming.rebind(alias, stub);
            Echo updated = (Echo) registry.lookup("alias");
            System.out.println(updated.equals(stub));
            System.out.println(updated.add(22, 20));
        } finally {
            registry.unbind("alias");
        }
        Remote first = LocateRegistry.getRegistry("127.0.0.1", port).lookup("left-first");
        Remote reversedOrder = Naming.lookup("//127.0.0.1:" + port + "/right-first");
        verifyPair(first);
        verifyPair(reversedOrder);
        System.out.println(first.getClass() != reversedOrder.getClass());
        Remote again = Naming.lookup("//127.0.0.1:" + port + "/left-first");
        System.out.println(first.getClass() == again.getClass());
        System.out.println(first.equals(again));
        Naming.bind(alias, first);
        try {
            verifyPair(registry.lookup("alias"));
            registry.rebind("alias", reversedOrder);
            verifyPair(Naming.lookup(alias));
        } finally {
            Naming.unbind(alias);
        }
    }
}
