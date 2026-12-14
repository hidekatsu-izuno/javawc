import java.io.IOException;
import java.io.InterruptedIOException;
import java.io.PipedInputStream;
import java.io.PipedOutputStream;
import java.util.Arrays;
import java.util.concurrent.CountDownLatch;

public class PipedByteStreamsProbe {
    static class Receiver extends PipedInputStream {
        int calls;

        Receiver(int capacity) { super(capacity); }

        @Override
        protected void receive(int value) throws IOException {
            calls++;
            super.receive(value);
        }

        void report() throws IOException {
            System.out.println(buffer.length + ":" + in + ":" + out + ":" + available() + ":" + calls);
        }
    }

    interface Action { void run() throws Exception; }

    static void error(Action op) throws Exception {
        try {
            op.run();
            System.out.println("accepted");
        } catch (IOException | RuntimeException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) throws Exception {
        error(() -> new PipedInputStream(0));
        Receiver in = new Receiver(4);
        PipedOutputStream out = new PipedOutputStream();
        in.report();
        error(in::read);
        error(() -> out.write(4));
        System.out.println(in.read(new byte[0]));
        in.connect(out);
        error(() -> in.connect(out));
        error(() -> out.connect(in));
        error(() -> out.write(null, 0, 0));
        error(() -> in.read(null, 0, 0));
        error(() -> out.write(new byte[1], 0, 2));
        error(() -> in.read(new byte[1], 0, 2));
        out.write(-1);
        out.write(new byte[] {1, 2, 3});
        in.report();
        System.out.println(in.read());
        System.out.println(in.read());
        out.write(new byte[] {5, 6, 7}, 1, 2);
        in.report();
        byte[] buffer = new byte[6];
        System.out.println(in.read(buffer, 1, 3));
        System.out.println(Arrays.toString(buffer));
        in.report();
        out.write(new byte[] {9, 10, 11});
        in.report();
        out.close();
        out.flush();
        error(() -> out.write(1));
        out.write(new byte[0]);
        System.out.println(in.read(buffer));
        System.out.println(Arrays.toString(buffer));
        in.report();
        System.out.println(in.read());
        in.close();
        error(in::read);
        System.out.println(in.available());

        PipedOutputStream source = new PipedOutputStream();
        PipedInputStream sink = new PipedInputStream(source, 3);
        Thread producer = new Thread(() -> {
            try {
                source.write(new byte[] {1,2,3,4,5,6,7,8,9,-1});
                source.flush();
                source.close();
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        });
        producer.start();
        int sum = 0;
        for (int n; (n = sink.read(buffer)) >= 0; ) {
            for (int i = 0; i < n; i++) sum += buffer[i] & 255;
        }
        producer.join();
        System.out.println(sum);

        PipedInputStream drained = new PipedInputStream();
        PipedOutputStream once = new PipedOutputStream(drained);
        Thread single = new Thread(() -> {
            try { once.write(200); }
            catch (IOException e) { throw new IllegalStateException(e); }
        });
        single.start();
        single.join();
        System.out.println(drained.read());
        error(drained::read);

        PipedInputStream full = new PipedInputStream(1);
        PipedOutputStream blocked = new PipedOutputStream(full);
        blocked.write(42);
        CountDownLatch entered = new CountDownLatch(1);
        Thread sender = new Thread(() -> {
            try {
                entered.countDown();
                blocked.write(43);
            } catch (InterruptedIOException e) {
                System.out.println(Thread.currentThread().isInterrupted());
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        });
        sender.start();
        entered.await();
        sender.interrupt();
        sender.join();
        blocked.close();
        System.out.println(full.read());
        System.out.println(full.read());
    }
}
