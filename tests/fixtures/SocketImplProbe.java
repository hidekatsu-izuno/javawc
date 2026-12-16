import java.io.*;
import java.net.*;

@SuppressWarnings("deprecation")
public class SocketImplProbe {
    static class TCP extends SocketImpl {
        protected void create(boolean stream) { fd = new FileDescriptor(); }
        protected void connect(String host, int p) { port = p; }
        protected void connect(InetAddress host, int p) { address = host; port = p; }
        protected void connect(SocketAddress host, int timeout) {}
        protected void bind(InetAddress host, int p) { localport = p; }
        protected void listen(int backlog) {}
        protected void accept(SocketImpl impl) {}
        protected InputStream getInputStream() { return null; }
        protected OutputStream getOutputStream() { return null; }
        protected int available() { return 0; }
        protected void close() {}
        protected void sendUrgentData(int data) {}
        public void setOption(int id, Object value) {}
        public Object getOption(int id) { return null; }
        void probe() throws IOException {
            create(true);
            bind(null, 1010);
            connect("host", 3030);
            System.out.println(getFileDescriptor() == fd);
            System.out.println(toString());
            System.out.println(supportsUrgentData());
            setPerformancePreferences(1, 2, 3);
            System.out.println(supportedOptions().isEmpty());
            try { shutdownInput(); } catch (IOException e) { System.out.println(e.getMessage()); }
            try { shutdownOutput(); } catch (IOException e) { System.out.println(e.getMessage()); }
            try { setOption(StandardSocketOptions.TCP_NODELAY, true); }
            catch (UnsupportedOperationException e) { System.out.println(e.getMessage()); }
            try { getOption(null); } catch (NullPointerException e) { System.out.println("null option"); }
        }
    }
    static class UDP extends DatagramSocketImpl {
        protected void create() { fd = new FileDescriptor(); }
        protected void bind(int port, InetAddress host) { localPort = port; }
        protected void send(DatagramPacket p) {}
        protected int peek(InetAddress host) { return 0; }
        protected int peekData(DatagramPacket p) { return 0; }
        protected void receive(DatagramPacket p) {}
        protected void setTTL(byte ttl) {}
        protected byte getTTL() { return 0; }
        protected void setTimeToLive(int ttl) {}
        protected int getTimeToLive() { return 0; }
        protected void join(InetAddress host) {}
        protected void leave(InetAddress host) {}
        protected void joinGroup(SocketAddress host, NetworkInterface net) {}
        protected void leaveGroup(SocketAddress host, NetworkInterface net) {}
        protected void close() {}
        public void setOption(int id, Object value) {}
        public Object getOption(int id) { return null; }
        void probe() throws IOException {
            create();
            bind(4040, null);
            System.out.println(getLocalPort());
            System.out.println(getFileDescriptor() == fd);
            System.out.println(supportedOptions().size());
            try { connect(null, 42); } catch (SocketException e) { System.out.println(e.getMessage()); }
            try { disconnect(); } catch (UncheckedIOException e) { System.out.println(e.getMessage()); }
        }
    }
    public static void main(String[] args) throws IOException {
        SocketImplFactory tcp = TCP::new;
        DatagramSocketImplFactory udp = UDP::new;
        ((TCP) tcp.createSocketImpl()).probe();
        ((UDP) udp.createDatagramSocketImpl()).probe();
    }
}
