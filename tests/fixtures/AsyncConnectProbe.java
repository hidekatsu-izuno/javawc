package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.net.ConnectException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import jdk.internal.misc.Unsafe;

public class AsyncConnectProbe {
    private static final int CONNECT_INTEREST = 4 | (1 << 30);

    public static int exercise() throws IOException {
        InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
        Unsafe memory = new Unsafe();
        long event = memory.allocate(EPoll.SIZE);
        int selector = EPoll.create();
        FileDescriptor listening = Net.open(false, true);
        FileDescriptor closedPort = Net.open(false, true);
        FileDescriptor client = Net.open(false, true);
        FileDescriptor refused = Net.open(false, true);
        FileDescriptor accepted = new FileDescriptor();
        try {
            Net.bind(listening, false, loopback);
            Net.bind(closedPort, false, loopback);
            Net.listen(listening, 4);
            IOUtil.configureBlocking(client, false);
            IOUtil.configureBlocking(refused, false);
            int clientFd = IOUtil.fdVal(client);
            int refusedFd = IOUtil.fdVal(refused);
            check(Net.beginConnect(false, client, loopback, Net.port(listening)) == 0, "successful connect is pending");
            check(EPoll.ctl(selector, 1, clientFd, CONNECT_INTEREST) == 0, "register successful connect");
            check(EPoll.wait(selector, event, 1, 2000) == 1 && EPoll.descriptor(memory, event) == clientFd
                && (EPoll.events(memory, event) & 4) != 0, "successful completion is writable");
            UnixAsynchronousSocketChannelImpl.finish(clientFd);
            check(Net.pollConnect(client, 0), "completed connection remains ready");
            InetSocketAddress[] peer = new InetSocketAddress[1];
            check(Net.accept(listening, accepted, peer) == 1 && peer[0].getPort() == Net.port(client), "accepted completed connect");

            check(Net.beginConnect(false, refused, loopback, Net.port(closedPort)) == 0, "refusal is deferred to readiness");
            check(EPoll.ctl(selector, 1, refusedFd, CONNECT_INTEREST) == 0, "register refused connect");
            check(EPoll.wait(selector, event, 1, 2000) == 1 && EPoll.descriptor(memory, event) == refusedFd
                && (EPoll.events(memory, event) & 8) != 0, "connection refusal reaches the selector");
            expectRefusal(refusedFd);
            expectRefusal(refusedFd);
            UnixDispatcher.close(refused);
            try {
                UnixAsynchronousSocketChannelImpl.finish(refusedFd);
                throw new AssertionError("closed connect descriptor completed");
            } catch (IOException expected) {}
            return 42;
        } finally {
            UnixDispatcher.close(accepted);
            UnixDispatcher.close(refused);
            UnixDispatcher.close(client);
            UnixDispatcher.close(closedPort);
            UnixDispatcher.close(listening);
            UnixFileDispatcherImpl.closeIntFD(selector);
            memory.free(event);
        }
    }

    private static void expectRefusal(int fd) throws IOException {
        try {
            UnixAsynchronousSocketChannelImpl.finish(fd);
            throw new AssertionError("refused connection completed");
        } catch (ConnectException expected) {
            check("Connection refused".equals(expected.getMessage()), "preserved socket error");
        }
    }

    private static void check(boolean condition, String message) {
        if (!condition) {
            System.err.println(message);
            throw new AssertionError(message);
        }
    }
}

final class UnixAsynchronousSocketChannelImpl {
    private static native void checkConnect(int fd) throws IOException;

    static void finish(int fd) throws IOException {
        checkConnect(fd);
    }
}
