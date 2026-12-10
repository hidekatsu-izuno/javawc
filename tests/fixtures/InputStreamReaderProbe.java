import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

public class InputStreamReaderProbe {
    private static final class Chunks extends InputStream {
        private final byte[] bytes;
        private final int chunkSize;
        private final boolean ready;
        private int offset;

        Chunks(byte[] bytes, int chunkSize, boolean ready) {
            this.bytes = bytes;
            this.chunkSize = chunkSize;
            this.ready = ready;
        }

        @Override public int read() { throw new AssertionError("single-byte read"); }

        @Override public int read(byte[] target, int start, int count) {
            System.out.println("source read " + offset + "/" + start + "/" + count);
            if (offset == bytes.length) return -1;
            int length = Math.min(Math.min(chunkSize, count), bytes.length - offset);
            System.arraycopy(bytes, offset, target, start, length);
            offset += length;
            return length;
        }

        @Override public int available() {
            System.out.println("source available " + offset);
            return ready ? bytes.length - offset : 0;
        }

        @Override public void close() { System.out.println("source closed"); }
    }

    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"UTF-8", "UTF-16", "UTF-16LE", "UTF-16BE", "US-ASCII",
                "ISO-8859-1", "windows-1252", "Shift_JIS", "ISO-2022-JP"}) {
            System.out.println(name + "/" + new InputStreamReader(empty(), name).getEncoding());
        }
        byte[] text = "A😀B".getBytes(StandardCharsets.UTF_8);
        for (boolean ready : new boolean[]{false, true}) {
            for (int chunk : new int[]{1, 8}) {
                System.out.println("chunk " + chunk + "/" + ready);
                InputStreamReader reader = new InputStreamReader(new Chunks(text, chunk, ready));
                for (int i = 0; i < 6; i++) show(reader, 2);
            }
        }
        InputStreamReader one = new InputStreamReader(new Chunks(text, 9, true), StandardCharsets.UTF_8);
        System.out.println("one " + one.read() + "/" + one.ready());
        show(one, 1);
        show(one, 2);
        show(one, 2);
        byte[] bad = {65, (byte) 0xed, (byte) 0xa0, (byte) 0x80, 66};
        CharsetDecoder decoder = StandardCharsets.UTF_8.newDecoder();
        InputStreamReader report = new InputStreamReader(new Chunks(bad, 8, true), decoder);
        show(report, 5);
        show(report, 5);
        decoder.onMalformedInput(CodingErrorAction.IGNORE);
        show(report, 5);
        report.close();
        report.close();
        System.out.println("closed encoding " + report.getEncoding());
        error(() -> report.read(null, -1, 0));
        error(() -> report.ready());
        byte[] utf16 = {(byte) 0xff, (byte) 0xfe, 65, 0, 0x3d, (byte) 0xd8, 0, (byte) 0xde, 66, 0};
        InputStreamReader little = new InputStreamReader(new Chunks(utf16, 1, true), StandardCharsets.UTF_16);
        show(little, 4);
        show(little, 2);
        CharsetDecoder replacement = Charset.forName("windows-1252").newDecoder()
            .onUnmappableCharacter(CodingErrorAction.REPLACE).replaceWith("*");
        show(new InputStreamReader(new Chunks(new byte[]{(byte) 0x80, (byte) 0x8d, 65}, 8, true), replacement), 5);
        error(() -> new InputStreamReader(null));
        error(() -> new InputStreamReader(empty(), (Charset) null));
        error(() -> new InputStreamReader(empty(), (CharsetDecoder) null));
        error(() -> new InputStreamReader(empty(), (String) null));
        error(() -> new InputStreamReader(empty(), "bad/charset"));
        InputStreamReader emptyReader = new InputStreamReader(empty());
        show(emptyReader, 0);
        error(() -> emptyReader.read(null, -1, 0));
        error(() -> emptyReader.read(null, 0, 0));
        error(() -> emptyReader.read(new char[2], -1, 0));
        System.out.println("empty ready " + emptyReader.ready());
        InputStreamReader broken = new InputStreamReader(new InputStream() {
            @Override public int read() { return -1; }
            @Override public int available() throws IOException { throw new IOException("available"); }
            @Override public int read(byte[] bytes, int offset, int count) { return 0; }
            @Override public void close() throws IOException { throw new IOException("source failure"); }
        });
        System.out.println("broken ready " + broken.ready());
        error(() -> broken.read());
        error(() -> broken.close());
        error(() -> broken.close());
        System.out.println("broken closed " + broken.getEncoding());

        CharsetDecoder ending = StandardCharsets.UTF_8.newDecoder();
        InputStreamReader incomplete = new InputStreamReader(
            new ByteArrayInputStream(new byte[]{65, (byte) 0xf0, (byte) 0x9f}), ending);
        show(incomplete, 5);
        show(incomplete, 5);
        error(() -> incomplete.read());
        ending.onMalformedInput(CodingErrorAction.REPLACE);
        error(() -> incomplete.read());
        ending.reset();
        show(incomplete, 5);
    }

    private static void show(InputStreamReader reader, int count) {
        char[] characters = new char[count + 2];
        String result;
        try {
            result = "read " + reader.read(characters, 1, count);
        } catch (IOException error) {
            result = error.getClass().getSimpleName() + "/" + error.getMessage();
        }
        int[] units = new int[characters.length];
        for (int i = 0; i < characters.length; i++) units[i] = characters[i];
        System.out.println(result + "/" + Arrays.toString(units));
    }

    private static ByteArrayInputStream empty() { return new ByteArrayInputStream(new byte[0]); }

    private interface Call { void run() throws Exception; }

    private static void error(Call call) {
        try {
            call.run();
        } catch (Exception error) {
            System.out.println(error.getClass().getSimpleName() + "/" + error.getMessage());
        }
    }
}
