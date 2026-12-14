import java.util.Arrays;

@SuppressWarnings("deprecation")
public class StringBufferInputProbe {
    static class Input extends java.io.StringBufferInputStream {
        Input(String text) { super(text); }

        void report() {
            System.out.println(buffer.length() + ":" + pos + ":" + count + ":" + available());
        }

        void replace(String text, int start, int end) {
            buffer = text;
            pos = start;
            count = end;
        }
    }

    static void error(Runnable operation) {
        try {
            operation.run();
            System.out.println("accepted");
        } catch (RuntimeException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) throws Exception {
        error(() -> new Input(null));
        Input input = new Input("\u00ff\u0100\ud83d\ude01\u20ac\u0000z");
        input.report();
        System.out.println(input.markSupported());
        System.out.println(input.skip(Long.MIN_VALUE));
        System.out.println(input.read());
        System.out.println(input.read());
        input.mark(5);
        byte[] data = new byte[8];
        System.out.println(input.read(data, data.length, 0));
        System.out.println(input.read(data, 2, 6));
        System.out.println(Arrays.toString(data));
        input.report();
        System.out.println(input.read());
        System.out.println(input.read(new byte[0]));
        error(() -> input.read(null, 0, 0));
        error(() -> input.read(data, -1, 1));
        error(() -> input.read(data, 0, -1));
        error(() -> input.read(data, 1, Integer.MAX_VALUE));
        input.reset();
        input.report();
        System.out.println(input.skip(1));
        System.out.println(input.skip(Long.MAX_VALUE));
        input.close();
        input.reset();
        System.out.println(input.read(data));
        System.out.println(Arrays.toString(data));
        input.replace("012345", 2, 5);
        input.report();
        System.out.println(input.read());
        System.out.println(input.read(data));
        System.out.println(Arrays.toString(data));
        input.report();
    }
}
