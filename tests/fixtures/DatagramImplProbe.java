import java.net.*;
import java.io.*;
import java.util.*;

@SuppressWarnings({"deprecation","removal"})
public class DatagramImplProbe {
    static class Impl extends DatagramSocketImpl {
        Map<Integer,Object> options = new HashMap<>();
        protected void create() { System.out.println("create"); fd = new FileDescriptor(); }
        protected void bind(int port, InetAddress local) throws SocketException {
            if (port == 3000) throw new SocketException("rejected");
            System.out.println("bind " + port + "/" + local.isAnyLocalAddress());
            localPort = port == 0 ? 4545 : port;
            options.put(SO_BINDADDR, local);
        }
        protected void send(DatagramPacket p) {
            System.out.println("send " + p.getPort() + "/" + p.getData()[p.getOffset()]);
        }
        protected void receive(DatagramPacket p) {
            p.getData()[p.getOffset()] = 42;
            p.setLength(1);
        }
        protected void connect(InetAddress a, int p) { System.out.println("connect " + p); }
        protected void disconnect() { System.out.println("disconnect"); }
        protected int peek(InetAddress a) {return 0;}
        protected int peekData(DatagramPacket p) {return 0;}
        protected void setTTL(byte b) {}
        protected byte getTTL() {return 1;}
        protected void setTimeToLive(int ttl) {}
        protected int getTimeToLive() {return 1;}
        protected void join(InetAddress a) {}
        protected void leave(InetAddress a) {}
        protected void joinGroup(SocketAddress a, NetworkInterface n) {}
        protected void leaveGroup(SocketAddress a, NetworkInterface n) {}
        protected void close() { System.out.println("close"); }
        public void setOption(int id, Object value) {
            System.out.println("set " + id + "/" + value);
            options.put(id, value);
        }
        public Object getOption(int id) { return options.get(id); }
    }
    static class Direct extends DatagramSocket {
        Direct(Impl impl) { super(impl); }
    }
    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        Direct direct = new Direct(new Impl());
        System.out.println("constructed " + direct.isBound());
        direct.setSoTimeout(25);
        direct.setBroadcast(true);
        System.out.println(direct.getSoTimeout() + "/" + direct.getBroadcast());
        direct.bind(new InetSocketAddress(loop, 1234));
        System.out.println(direct.getLocalPort() + "/" + direct.getLocalAddress().equals(loop));
        byte[] data = {3, 4, 5};
        DatagramPacket p = new DatagramPacket(data, 1, 2, loop, 6789);
        direct.send(p);
        direct.receive(p);
        System.out.println(data[1] + "/" + p.getLength());
        direct.connect(loop, 6789);
        direct.send(new DatagramPacket(data, 0, 1));
        direct.disconnect();
        direct.close();
        direct.close();
        System.out.println(direct.isClosed() + "/" + direct.isBound());
        Direct failed = new Direct(new Impl());
        try { failed.bind(new InetSocketAddress(loop, 3000)); }
        catch (SocketException e) { System.out.println(e.getMessage() + "/" + failed.isBound()); }
        DatagramSocketImplFactory factory = Impl::new;
        DatagramSocket.setDatagramSocketImplFactory(factory);
        try (DatagramSocket s = new DatagramSocket()) {
            System.out.println("factory " + s.isBound() + "/" + s.getLocalPort());
            System.out.println(((InetSocketAddress)s.getLocalSocketAddress()).getPort());
        }
        try (DatagramSocket s = new DatagramSocket((SocketAddress)null)) {
            System.out.println("unbound " + s.isBound());
            s.send(p);
        }
        try { DatagramSocket.setDatagramSocketImplFactory(factory); }
        catch (SocketException e) { System.out.println(e.getMessage()); }
    }
}
