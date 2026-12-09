package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.net.InetAddress;
import jdk.internal.misc.Unsafe;

public class DatagramPreCloseProbe {
    static final class SelectorWaiter extends Thread {
        final int selector;
        final long events;
        boolean entered;
        int result;

        SelectorWaiter(int selector, long events) {
            this.selector = selector;
            this.events = events;
        }

        public void run() {
            entered = true;
            try {
                result = EPoll.wait(selector, events, 1, 1000);
            } catch (IOException failure) {
                result = -99;
            }
        }
    }

    static final class Reader extends Thread {
        final FileDescriptor descriptor;
        final long buffer;
        boolean entered;
        int result;

        Reader(FileDescriptor descriptor, long buffer) {
            this.descriptor = descriptor;
            this.buffer = buffer;
        }

        public void run() {
            entered = true;
            try {
                result = DatagramDispatcher.read(descriptor, buffer, 8);
            } catch (IOException failure) {
                result = -99;
            }
        }
    }

    public static int blockedRead() throws IOException, InterruptedException {
        Unsafe memory = new Unsafe();
        long buffer = memory.allocate(8);
        FileDescriptor fd = Net.open(false);
        FileDescriptor rebound = Net.open(false);
        Reader reader = new Reader(fd, buffer);
        try {
            InetAddress loopback = InetAddress.getByAddress(new byte[] {127, 0, 0, 1});
            Net.bind(fd, false, loopback);
            int port = Net.port(fd);
            int descriptor = IOUtil.fdVal(fd);
            reader.start();
            Thread.yield();
            if (!reader.entered || !reader.isAlive()) return -1;
            UnixDispatcher.preClose(fd);
            if (IOUtil.fdVal(fd) != descriptor) return -2;
            Net.bindAt(rebound, false, loopback, port);
            reader.join();
            if (reader.result != -3 || Net.port(rebound) != port) return -3;
            return selectorWakeup(memory);
        } finally {
            UnixDispatcher.preClose(fd);
            reader.join();
            UnixDispatcher.close(fd);
            UnixDispatcher.close(rebound);
            memory.free(buffer);
        }
    }

    private static int selectorWakeup(Unsafe memory) throws IOException, InterruptedException {
        int selector = EPoll.create();
        EventFD event = new EventFD();
        long events = memory.allocate(EPoll.SIZE);
        SelectorWaiter waiter = new SelectorWaiter(selector, events);
        try {
            if (EPoll.ctl(selector, 1, event.fd, 1) != 0) return -4;
            waiter.start();
            Thread.yield();
            if (!waiter.entered || !waiter.isAlive()) return -5;
            event.set();
            waiter.join();
            return waiter.result == 1 && EPoll.descriptor(memory, events) == event.fd ? 42 : -6;
        } finally {
            event.set();
            waiter.join();
            event.close();
            UnixFileDispatcherImpl.closeIntFD(selector);
            memory.free(events);
        }
    }
}
