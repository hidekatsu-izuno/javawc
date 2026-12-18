import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import javax.net.ssl.*;

public class SslSocketAvailableProbe {
    static void exchange(SSLSocket socket, String protocol, boolean server) throws Exception {
        socket.setSoTimeout(15000);
        socket.setEnabledProtocols(new String[]{protocol});
        InputStream in = socket.getInputStream();
        if (in.available() != 0) throw new AssertionError("data before handshake");
        socket.startHandshake();
        OutputStream out = socket.getOutputStream();
        byte[] record = {42, 43, 44, 45, 46};
        if (!server) out.write(record);
        int before = in.available();
        if (in.read() != 42) throw new AssertionError("first byte");
        int afterOne = in.available();
        byte[] bytes = new byte[4];
        if (in.read(bytes, 1, 2) != 2 || bytes[1] != 43 || bytes[2] != 44)
            throw new AssertionError("bulk read");
        int afterThree = in.available();
        if (in.read() != 45 || in.read() != 46) throw new AssertionError("last bytes");
        System.out.println(before + "/" + afterOne + "/" + afterThree + "/" + in.available());
        if (server) out.write(record);
        System.out.println(socket.getSession().getProtocol());
        socket.close();
        if (in.available() != 0) throw new AssertionError("data after close");
    }

    public static void main(String[] args) throws Exception {
        SSLContext context = SslEnginePair.context();
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        if (args[0].equals("server")) {
            try (SSLServerSocket listener = (SSLServerSocket)context.getServerSocketFactory()
                    .createServerSocket(0, 1, loop)) {
                listener.setSoTimeout(20000);
                System.out.println(listener.getLocalPort());
                System.out.flush();
                try (SSLSocket socket = (SSLSocket)listener.accept()) {
                    exchange(socket, args[1], true);
                }
            }
        } else {
            SSLSocketFactory factory = context.getSocketFactory();
            int port = Integer.parseInt(args[2]);
            try (SSLSocket socket = (SSLSocket)(args.length == 3
                    ? factory.createSocket(loop, port)
                    : args[3].equals("host") ? factory.createSocket("127.0.0.1", port, loop, 0)
                    : factory.createSocket(loop, port, loop, 0))) {
                exchange(socket, args[1], false);
            }
        }
    }
}
