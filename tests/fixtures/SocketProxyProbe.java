import java.net.*;

public class SocketProxyProbe {
    public static void main(String[] args) throws Exception {
        try {
            new Socket((Proxy) null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        InetSocketAddress relay = new InetSocketAddress(loop, Integer.parseInt(args[0]));
        try (Socket direct = new Socket(Proxy.NO_PROXY)) {
            direct.connect(relay, 3000);
            direct.getOutputStream().write(65);
            System.out.println(direct.getInputStream().read());
        }
        for (Proxy.Type type : new Proxy.Type[] {Proxy.Type.SOCKS, Proxy.Type.HTTP}) {
            for (boolean unresolved : new boolean[]{false, true}) {
                InetSocketAddress target = unresolved
                        ? InetSocketAddress.createUnresolved("example.invalid", 9876)
                        : new InetSocketAddress(loop, 9876);
                try (Socket socket = new Socket(new Proxy(type, relay))) {
                    socket.setSoTimeout(3000);
                    socket.setTcpNoDelay(true);
                    socket.connect(target, 3000);
                    System.out.println(type + "/" + socket.getPort() + "/" + socket.getInetAddress()
                            + "/" + socket.getRemoteSocketAddress() + "/" + socket.getTcpNoDelay());
                    if (type == Proxy.Type.HTTP && args.length > 1 && socket.getInputStream().read() != 90) {
                        throw new AssertionError("missing tunnel data");
                    }
                    socket.getOutputStream().write(65);
                    System.out.println(socket.getInputStream().read());
                }
            }
        }
    }
}
