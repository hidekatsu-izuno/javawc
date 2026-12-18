import java.io.*;
import java.net.*;
import java.util.*;

public class CustomServerProbe extends ServerSocket {
    CustomServerProbe(SocketImpl impl) { super(impl); }
    void take(Socket target) throws IOException { implAccept(target); }
    static class Options extends CustomSocketProbe.Impl {
        int size;
        boolean fail;
        void inspectFields() {
            System.out.println((fd != null) + "/" + (address != null) + "/" + port + "/" + localport);
        }
        protected void accept(SocketImpl impl) throws IOException {
            Options target = (Options)impl;
            target.inspectFields();
            super.accept(impl);
            if (fail) throw new IOException("accept failed");
        }
        protected Set<SocketOption<?>> supportedOptions() {
            return Collections.singleton(StandardSocketOptions.SO_RCVBUF);
        }
        protected <T> void setOption(SocketOption<T> name, T value) {
            if (name != StandardSocketOptions.SO_RCVBUF) throw new UnsupportedOperationException();
            size = (Integer)value;
        }
        protected <T> T getOption(SocketOption<T> name) {
            return name.type().cast(size);
        }
    }
    public static void main(String[] args) throws Exception {
        try { new CustomServerProbe(null); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println("null"); }
        Options listener = new Options();
        Options target = new Options();
        try (CustomServerProbe server = new CustomServerProbe(listener);
             CustomSocketProbe.Client client = new CustomSocketProbe.Client(target)) {
            System.out.println(server.isBound() + "/" + server.getLocalPort());
            server.bind(new InetSocketAddress(InetAddress.getByName("127.0.0.1"), 9090), 0);
            System.out.println(server.getLocalSocketAddress());
            System.out.println(server.supportedOptions().contains(StandardSocketOptions.SO_RCVBUF));
            System.out.println(server.setOption(StandardSocketOptions.SO_RCVBUF, 16384) == server);
            System.out.println(server.getOption(StandardSocketOptions.SO_RCVBUF));
            listener.fail = true;
            try { server.take(client); throw new AssertionError(); }
            catch (IOException failure) { System.out.println(failure.getMessage()); }
            target.inspectFields();
            System.out.println(client.isConnected());
            listener.fail = false;
            server.take(client);
            CustomSocketProbe.inspect(client);
            System.out.println(client.getRemoteSocketAddress());
            InputStream stream = client.getInputStream();
            server.take(client);
            System.out.println(stream == client.getInputStream());
        }
    }
}
