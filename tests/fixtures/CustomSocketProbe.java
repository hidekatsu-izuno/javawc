import java.io.*;
import java.net.*;
import java.util.*;

@SuppressWarnings({"deprecation", "removal"})
public class CustomSocketProbe {
    static class Impl extends SocketImpl {
        final Map<Integer,Object> options = new HashMap<>();
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        protected void create(boolean stream) { System.out.println("create " + stream); fd = new FileDescriptor(); }
        protected void connect(String host, int p) { System.out.println("string"); port = p; }
        protected void connect(InetAddress host, int p) { System.out.println("address"); address = host; port = p; }
        protected void connect(SocketAddress host, int timeout) {
            InetSocketAddress a = (InetSocketAddress)host;
            System.out.println("connect " + a.getPort() + "/" + timeout);
            address = a.getAddress();
            port = a.getPort();
            if (localport == 0) localport = 4321;
        }
        protected void bind(InetAddress host, int p) {
            System.out.println("bind " + p); localport = p == 0 ? 1234 : p;
            address = host; options.put(SO_BINDADDR, host);
        }
        protected void listen(int backlog) { System.out.println("listen " + backlog); }
        protected void accept(SocketImpl impl) throws IOException {
            System.out.println("accept");
            Impl target = (Impl)impl;
            target.address = InetAddress.getByName("127.0.0.1");
            target.port = 8765;
            target.localport = localport;
        }
        protected InputStream getInputStream() { return new ByteArrayInputStream(new byte[]{42}); }
        protected OutputStream getOutputStream() { return out; }
        protected int available() { return 0; }
        protected void close() { System.out.println("close"); }
        protected void sendUrgentData(int data) { System.out.println("urgent " + data); }
        protected boolean supportsUrgentData() {return true;}
        protected void shutdownOutput() { System.out.println("shutdownOutput"); }
        protected void shutdownInput() { System.out.println("shutdownInput"); }
        public void setOption(int id, Object value) {
            System.out.println("set " + id + "=" + value);
            options.put(id, value);
        }
        public Object getOption(int id) { return options.get(id); }
    }
    static class Client extends Socket {
        Client(Impl impl) throws SocketException { super(impl); }
    }
    static void inspect(Socket client) throws Exception {
        System.out.println(client.isConnected() + "/" + client.isBound() + "/" + client.getLocalPort()
                + "/" + client.getPort() + "/" + client.getInetAddress().getHostAddress());
        System.out.println(client.getInputStream().read());
    }
    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        Impl impl = new Impl();
        Client client = new Client(impl);
        System.out.println(client.isConnected() + "/" + client.isBound() + "/" + client.getLocalPort());
        System.out.println(client.getSoTimeout() + "/" + client.getSoLinger());
        client.setSoLinger(true, 123);
        System.out.println(client.getSoLinger());
        client.setSoLinger(false, 0);
        System.out.println(client.getSoLinger());
        client.setSoTimeout(20);
        client.setTcpNoDelay(true);
        System.out.println(client.getSoTimeout() + "/" + client.getTcpNoDelay());
        client.bind(new InetSocketAddress(loop, 1001));
        client.connect(new InetSocketAddress(loop, 3456), 30);
        inspect(client);
        client.getOutputStream().write(33);
        System.out.println(impl.out.toByteArray()[0]);
        client.sendUrgentData(65);
        client.shutdownOutput();
        client.shutdownInput();
        System.out.println(client.isInputShutdown() + "/" + client.isOutputShutdown());
        client.close();
        client.close();
        System.out.println(client.isClosed() + "/" + client.isConnected());
        SocketImplFactory factory = Impl::new;
        Socket.setSocketImplFactory(factory);
        ServerSocket.setSocketFactory(factory);
        try (Socket s = new Socket(loop, 6789)) { inspect(s); }
        try (ServerSocket server = new ServerSocket(0, 25, loop)) {
            System.out.println(server.isBound() + "/" + server.getLocalPort());
            try (Socket child = server.accept()) { inspect(child); }
        }
        try { Socket.setSocketImplFactory(factory); } catch (SocketException e) {System.out.println(e.getMessage());}
        try { ServerSocket.setSocketFactory(factory); } catch (SocketException e) {System.out.println(e.getMessage());}
    }
}
