import java.io.*;
import java.rmi.*;
import java.rmi.server.*;

@SuppressWarnings("deprecation")
public class RmiSkeletonProbe {
    static final long HASH = 0x1234567801234567L;
    static final long MIX = -247621663168975578L;
    static final long TOUCH = 4893357934183611758L;
    static final long ADD = 5782334258383670779L;
    static final long MULTIPLY = -5129629657480565802L;
    static final Operation[] OPS = {
        new Operation("int[] add(int, int[])"), new Operation("long multiply(long)")
    };
    public interface Calculator extends Remote {
        int[] add(int n, int[] values) throws RemoteException;
        long multiply(long value) throws RemoteException;
        double mix(boolean z, byte b, short s, char c, int i, long j, float f, double d, String text)
                throws RemoteException;
        void touch() throws RemoteException;
    }
    public static class Service implements Calculator {
        public long multiply(long value) { return value * 3; }
        int calls;
        int modern;
        public void touch() { calls++; }
        public double mix(boolean z, byte b, short s, char c, int i, long j, float f, double d, String text) {
            if (!z || b != -3 || s != -1024 || c != '\u3042' || i != 123 || j != 9876543210L
                    || f != 0.25f || d != -1.5 || !"mixed".equals(text)) throw new AssertionError();
            return f + d;
        }
        int[] saved;
        public int[] add(int n, int[] values) {
            calls++;
            if (n < 0) throw new IllegalArgumentException("negative");
            values[0] += n;
            saved = values;
            return values;
        }
    }
    public static class Service_Stub extends RemoteStub implements Calculator {
        public Service_Stub(RemoteRef r) { super(r); }
        public void touch() throws RemoteException {
            try {
                Object value = ref.invoke(this, Calculator.class.getMethod("touch"), null, TOUCH);
                if (value != null) throw new AssertionError("void");
            } catch (RemoteException | RuntimeException e) {
                throw e;
            } catch (Exception e) {
                throw new UnexpectedException("touch", e);
            }
        }
        public double mix(boolean z, byte b, short s, char c, int i, long j, float f, double d, String text)
                throws RemoteException {
            try {
                return (Double)ref.invoke(this, Calculator.class.getMethod("mix", boolean.class,
                        byte.class, short.class, char.class, int.class, long.class,
                        float.class, double.class, String.class),
                        new Object[]{z, b, s, c, i, j, f, d, text}, MIX);
            } catch (RemoteException | RuntimeException e) {
                throw e;
            } catch (Exception e) {
                throw new UnexpectedException("mix", e);
            }
        }
        public long multiply(long value) throws RemoteException {
            RemoteCall call = ref.newCall(this, OPS, 1, HASH);
            try {
                call.getOutputStream().writeLong(value);
                ref.invoke(call);
                try {
                    return call.getInputStream().readLong();
                } finally {
                    ref.done(call);
                }
            } catch (RemoteException | RuntimeException e) {
                throw e;
            } catch (Exception e) {
                throw new UnexpectedException("unexpected", e);
            }
        }
        public int[] add(int n, int[] values) throws RemoteException {
            RemoteCall call = ref.newCall(this, OPS, 0, n == 99 ? 0 : HASH);
            try {
                ObjectOutput out = call.getOutputStream();
                out.writeInt(n);
                out.writeObject(values);
                ref.invoke(call);
                try {
                    return (int[])call.getInputStream().readObject();
                } finally {
                    ref.done(call);
                }
            } catch (RemoteException | RuntimeException e) {
                throw e;
            } catch (Exception e) {
                throw new UnexpectedException("unexpected", e);
            }
        }
    }

    public static class Service_Skel implements Skeleton {
        public Operation[] getOperations() { return OPS.clone(); }
        public void dispatch(Remote receiver, RemoteCall call, int number, long hash) throws Exception {
            if (!"127.0.0.1".equals(RemoteServer.getClientHost())) throw new AssertionError();
            if (number == -1) {
                Service server = (Service)receiver;
                server.modern++;
                if (hash == TOUCH) {
                    call.releaseInputStream();
                    server.touch();
                    call.getResultStream(true);
                    return;
                }
                if (hash == MIX) {
                    ObjectInput in = call.getInputStream();
                    double result = server.mix(in.readBoolean(), in.readByte(), in.readShort(), in.readChar(),
                            in.readInt(), in.readLong(), in.readFloat(), in.readDouble(), (String)in.readObject());
                    call.releaseInputStream();
                    call.getResultStream(true).writeDouble(result);
                    return;
                }
                if (hash == ADD) number = 0;
                else if (hash == MULTIPLY) number = 1;
                else throw new UnmarshalException("unknown skeleton method");
            } else if (hash != HASH) throw new SkeletonMismatchException("hash mismatch");
            if (number == 1) {
                long value = call.getInputStream().readLong();
                call.releaseInputStream();
                if (value < 0) {
                    call.getResultStream(false).writeObject(new IllegalStateException("failure reply"));
                } else {
                    call.getResultStream(true).writeLong(((Service)receiver).multiply(value));
                }
                return;
            }
            if (number != 0) throw new UnmarshalException("invalid operation");
            int n;
            int[] values;
            try {
                ObjectInput in = call.getInputStream();
                n = in.readInt();
                values = (int[])in.readObject();
            } finally {
                call.releaseInputStream();
            }
            int[] result = ((Service)receiver).add(n, values);
            call.getResultStream(true).writeObject(result);
        }
    }

    public static class Missing extends Service implements Calculator {}
    public static class Missing_Stub extends Service_Stub {
        public Missing_Stub(RemoteRef r) { super(r); }
    }

    static void report(Throwable ex) {
        int client = 0, server = 0;
        for (StackTraceElement frame : ex.getStackTrace()) {
            if (frame.getMethodName().equals("main")) client++;
            if (frame.getMethodName().equals("dispatch")
                    && frame.getClassName().equals(Service_Skel.class.getName())) server++;
        }
        System.out.println(ex.getMessage() + " client=" + client + " server=" + server);
    }

    public static void main(String[] args) throws Exception {
        Service service = new Service();
        Calculator stub = (Calculator) UnicastRemoteObject.exportObject(service, 0);
        int[] data = {5};
        try {
            System.out.println(stub.multiply(12345678901L));
            try { stub.multiply(-1); }
            catch (IllegalStateException expected) { report(expected); }
            int[] reply = stub.add(8, data);
            System.out.println(reply[0]);
            System.out.println(data[0]);
            reply[0] = 100;
            System.out.println(service.saved[0]);
            try { stub.add(-1, data); }
            catch (IllegalArgumentException expected) { report(expected); }
            try { stub.add(99, data); }
            catch (ServerException expected) {
                System.out.println(expected.getCause() instanceof SkeletonMismatchException);
                System.out.println(expected.getCause().getMessage());
            }
            System.out.println(stub.add(11, data)[0]);
            System.out.println(service.calls);
            stub.touch();
            System.out.println(stub.mix(true, (byte)-3, (short)-1024, '\u3042', 123,
                    9876543210L, 0.25f, -1.5, "mixed"));
            RemoteRef ref = ((RemoteStub) stub).getRef();
            int[] copy = (int[])ref.invoke(stub, Calculator.class.getMethod("add", int.class, int[].class),
                    new Object[]{3, data}, ADD);
            System.out.println(copy[0]);
            System.out.println(data[0]);
            System.out.println(ref.invoke(stub, Calculator.class.getMethod("multiply", long.class),
                    new Object[]{9876543210L}, MULTIPLY));
            try { ref.invoke(stub, Calculator.class.getMethod("touch"), null, 0L); }
            catch (ServerException e) { System.out.println(e.getCause().getMessage()); }
            System.out.println(service.modern);
            System.out.println(service.calls);
        } finally {
            UnicastRemoteObject.unexportObject(service, true);
        }
        try { stub.add(1, data); }
        catch (NoSuchObjectException expected) { System.out.println("revoked"); }
        Service missing = new Missing();
        Calculator old = (Calculator) UnicastRemoteObject.exportObject(missing, 0);
        try {
            old.add(2, data);
        } catch (ServerException expected) {
            System.out.println(expected.getCause() instanceof UnmarshalException);
            System.out.println(expected.getCause().getMessage());
        } finally {
            UnicastRemoteObject.unexportObject(missing, true);
        }
    }
}
