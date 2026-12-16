import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;
import java.rmi.server.UnicastRemoteObject;

public class RmiCallServer implements RmiExternalCallProbe.Echo {
    private int calls;
    public RmiExternalCallProbe.Envelope relay(RmiExternalCallProbe.Echo callback,
                                              RmiExternalCallProbe.Envelope data)
            throws java.rmi.RemoteException {
        if (!data.matches(callback)) throw new IllegalArgumentException("callback identity");
        data.result = callback.add(19, 23);
        return data;
    }
    public String echo(String text) { calls++; return text == null ? null : "echo:" + text; }
    public int add(int a, int b) { calls++; return a + b; }
    public long combine(byte b, char c, short s, int i, long n) { calls++; return b+c+s+i+n; }
    public double scale(boolean flip, float f, double d) { calls++; return (flip ? -f : f) * d; }
    public void reset() { calls = 0; }
    public int[] reverse(int[] data) {
        calls++;
        int tmp = data[0];
        data[0] = data[2];
        data[2] = tmp;
        return data;
    }
    public RmiExternalCallProbe.Parcel update(RmiExternalCallProbe.Parcel first, int delta,
                                              RmiExternalCallProbe.Parcel second) {
        calls++;
        if (first != second || first.references[0] != first.numbers || first.references[1] != first)
            throw new IllegalArgumentException("lost references");
        first.numbers[1] += delta;
        first.label = "after";
        return first;
    }
    public int fail(int code) throws RmiExternalCallProbe.Fault {
        calls++;
        throw new RmiExternalCallProbe.Fault(code);
    }
    public void reject(Object value) throws java.rmi.RemoteException {
        calls++;
        if (value == null) throw new java.rmi.RemoteException("missing");
        throw new AssertionError("rejected");
    }
    public int count() { return calls; }
    public static class Pair {
        int number;
        public int shared() { return ++number; }
        public String left() { number = 0; return "left"; }
        public long right(long n) { return n + 31; }
    }
    public static class Forward extends Pair implements RmiExternalCallProbe.Left, RmiExternalCallProbe.Right {}
    public static class Reverse extends Pair implements RmiExternalCallProbe.Right, RmiExternalCallProbe.Left {}
    static final Forward forward = new Forward();
    static final Reverse reverse = new Reverse();
    static final RmiCallServer callback = new RmiCallServer();
    static final RmiCallServer service = new RmiCallServer();
    public static void main(String[] args) throws Exception {
        RmiListServer sockets = new RmiListServer();
        Registry registry = LocateRegistry.createRegistry(0, null, sockets);
        registry.bind("service", UnicastRemoteObject.exportObject(service, 0, null, new RmiListServer()));
        registry.bind("callback", UnicastRemoteObject.exportObject(callback, 0, null, new RmiListServer()));
        registry.bind("left-first", UnicastRemoteObject.exportObject(forward, 0, null, new RmiListServer()));
        registry.bind("right-first", UnicastRemoteObject.exportObject(reverse, 0, null, new RmiListServer()));
        System.out.println(sockets.port);
        System.out.flush();
        Thread.sleep(300000);
    }
}
