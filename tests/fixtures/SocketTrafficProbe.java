import java.net.*;

public class SocketTrafficProbe {
    private static void traffic(Socket socket, int value) {
        try {
            socket.setTrafficClass(value);
            System.out.println("traffic " + socket.getTrafficClass());
        } catch (Exception e) { System.out.println(e.getClass().getName() + " " + e.getMessage()); }
    }
    private static void describe(ServerSocket server, Socket socket) {
        System.out.println(server.toString().replace(Integer.toString(server.getLocalPort()), "PORT"));
        System.out.println(socket.toString().replace(Integer.toString(socket.getPort()), "REMOTE")
                .replace(Integer.toString(socket.getLocalPort()), "LOCAL"));
    }
    public static void main(String[] args) throws Exception {
        ServerSocket server = new ServerSocket();
        Socket socket = new Socket();
        describe(server, socket);
        traffic(socket, -1);
        traffic(socket, 256);
        traffic(socket, 16);
        InetAddress loop = InetAddress.getByAddress(new byte[]{127,0,0,1});
        server.bind(new InetSocketAddress(loop, 0));
        socket.connect(new InetSocketAddress(loop, server.getLocalPort()));
        try (Socket peer = server.accept()) {
            describe(server, socket);
            System.out.println("connected " + socket.getTrafficClass());
            traffic(socket, 32);
        }
        try (Socket bound = new Socket("127.0.0.1", server.getLocalPort(), loop, 0);
             Socket accepted = server.accept()) {
            System.out.println("bound " + bound.getLocalAddress().equals(loop) + "/"
                    + (accepted.getPort() == bound.getLocalPort()));
            bound.getOutputStream().write(42);
            System.out.println(accepted.getInputStream().read());
        }
        socket.close();
        server.close();
        traffic(socket, 16);
        describe(server, socket);
    }
}
