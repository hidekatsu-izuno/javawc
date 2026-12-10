import java.io.IOException;
import java.io.InterruptedIOException;
import java.io.PipedReader;
import java.io.PipedWriter;
import java.util.concurrent.CountDownLatch;

public class PipedCharacterStreamsProbe {
    private interface Action {
        void run() throws Exception;
    }

    private static void error(Action action) throws Exception {
        try {
            action.run();
            System.out.println("accepted");
        } catch (IOException | RuntimeException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        error(() -> new PipedReader(0));
        PipedReader reader = new PipedReader(3);
        PipedWriter writer = new PipedWriter();
        error(reader::read);
        error(() -> writer.write('x'));
        writer.flush();
        reader.connect(writer);
        error(() -> new PipedWriter(reader));
        error(() -> writer.connect(new PipedReader()));
        System.out.println("ready:" + reader.ready());
        writer.write("abc");
        System.out.println("ready and first:" + reader.ready() + ':' + (char) reader.read());
        writer.write('d');
        char[] result = {'X', 'X', 'X', 'X', 'X'};
        System.out.println("range:" + reader.read(result, 1, 3) + ':' + new String(result));
        System.out.println("zero:" + reader.read(result, 2, 0));
        error(() -> reader.read(result, 4, 2));
        error(() -> writer.write(new char[1], 0, 2));
        error(() -> reader.read(null, 0, 0));
        writer.write('\ud840');
        writer.close();
        System.out.println("tail:" + reader.read() + ':' + reader.read() + ':' + reader.ready());
        error(() -> writer.write(7));
        error(writer::flush);
        writer.write(new char[0], 0, 0);
        reader.close();
        error(reader::read);
        PipedWriter closed = new PipedWriter();
        closed.close();
        error(() -> closed.connect(new PipedReader()));

        PipedWriter source = new PipedWriter();
        PipedReader sink = new PipedReader(source, 2);
        Thread producer = new Thread(() -> {
            try {
                source.write("abcdefghij");
                source.flush();
                source.close();
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
        });
        producer.start();
        StringBuilder threaded = new StringBuilder();
        char[] bulk = new char[7];
        for (int length; (length = sink.read(bulk)) >= 0; ) {
            threaded.append(bulk, 0, length);
        }
        producer.join();
        System.out.println("concurrent:" + threaded);

        PipedReader deadWriter = new PipedReader(2);
        PipedWriter tailWriter = new PipedWriter(deadWriter);
        Thread once = new Thread(() -> {
            try {
                tailWriter.write('w');
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
        });
        once.start();
        once.join();
        System.out.println("stranded data:" + (char) deadWriter.read());
        error(deadWriter::ready);

        PipedReader deadReader = new PipedReader(2);
        PipedWriter one = new PipedWriter(deadReader);
        one.write('r');
        Thread finished = new Thread(() -> {
            try {
                deadReader.read();
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
        });
        finished.start();
        finished.join();
        error(() -> one.write('s'));

        PipedReader interruptible = new PipedReader();
        PipedWriter keepOpen = new PipedWriter(interruptible);
        CountDownLatch entered = new CountDownLatch(1);
        Thread interrupted = new Thread(() -> {
            try {
                entered.countDown();
                interruptible.read();
            } catch (InterruptedIOException expected) {
                System.out.println("interrupt:" + Thread.currentThread().isInterrupted());
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
        });
        interrupted.start();
        entered.await();
        interrupted.interrupt();
        interrupted.join();
        keepOpen.close();

        PipedReader full = new PipedReader(1);
        PipedWriter blockedWriter = new PipedWriter(full);
        blockedWriter.write('x');
        CountDownLatch attempted = new CountDownLatch(1);
        Thread blocked = new Thread(() -> {
            try {
                attempted.countDown();
                blockedWriter.write('y');
            } catch (InterruptedIOException expected) {
                System.out.println("writer interrupt:" + Thread.currentThread().isInterrupted());
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
        });
        blocked.start();
        attempted.await();
        blocked.interrupt();
        blocked.join();
        blockedWriter.close();
        System.out.println("remaining:" + (char) full.read() + ':' + full.read());
    }
}
