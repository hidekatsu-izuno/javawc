import java.io.*;
import java.net.*;

public class SocketImplAcceptProbe extends ServerSocket {
    SocketImplAcceptProbe(InetAddress loop) throws IOException {
        super(0, 1, loop);
        setSoTimeout(3000);
    }
    public static void main(String[] args) throws Exception {
        InetAddress loop = InetAddress.getByName("127.0.0.1");
        try (SocketImplAcceptProbe server = new SocketImplAcceptProbe(loop);
             Socket peer = new Socket(loop, server.getLocalPort());
             Socket target = new Socket()) {
            server.implAccept(target);
            target.setSoTimeout(3000);
            peer.setSoTimeout(3000);
            System.out.println(target.isBound() + "/" + target.isConnected());
            System.out.println(target.getLocalPort() == server.getLocalPort());
            System.out.println(target.getPort() == peer.getLocalPort());
            peer.getOutputStream().write(new byte[]{85, 86, 87});
            System.out.println(target.getInputStream().read());
            System.out.println(target.getInputStream().available());
            System.out.println(target.getInputStream().read());
            System.out.println(target.getInputStream().available());
            System.out.println(target.getInputStream().read());
            target.getOutputStream().write(86);
            System.out.println(peer.getInputStream().read());
            if (Integer.parseInt(System.getProperty("java.specification.version").replace("1.", "")) >= 21) {
                InputStream previousInput = target.getInputStream();
                OutputStream previousOutput = target.getOutputStream();
                try (Socket next = new Socket(loop, server.getLocalPort())) {
                    next.setSoTimeout(3000);
                    server.implAccept(target);
                    System.out.println(target.getSoTimeout());
                    System.out.println(peer.getInputStream().read());
                    System.out.println(previousInput == target.getInputStream());
                    System.out.println(previousOutput == target.getOutputStream());
                    next.getOutputStream().write(87);
                    System.out.println(target.getInputStream().read());
                    target.getOutputStream().write(88);
                    System.out.println(next.getInputStream().read());
                    previousInput.close();
                    System.out.println(target.isClosed());
                }
                target.close();
                try (Socket last = new Socket(loop, server.getLocalPort())) {
                    last.setSoTimeout(3000);
                    try { server.implAccept(target); throw new AssertionError(); }
                    catch (SocketException expected) { System.out.println(target.isClosed()); }
                    System.out.println(last.getInputStream().read());
                }
            }
        }
    }
}
