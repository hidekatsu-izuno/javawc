import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.CodingErrorAction;
import java.util.Arrays;

public class Utf32Probe {
    static void decode(Charset cs, byte[] bytes, int capacity, int split) {
        CharsetDecoder decoder = cs.newDecoder();
        CharBuffer output = CharBuffer.allocate(capacity);
        ByteBuffer input = ByteBuffer.wrap(bytes);
        input.limit(split);
        String first = decoder.decode(input, output, false).toString();
        int consumed = input.position();
        input.limit(bytes.length);
        String second = decoder.decode(input, output, true).toString();
        output.flip();
        System.out.println(first + "/" + consumed + "/" + second + "/" + input.position()
            + "/" + output.toString().hashCode());
    }

    static void test(Charset cs) throws Exception {
        CharsetDecoder decoder = cs.newDecoder();
        CharsetEncoder encoder = cs.newEncoder();
        System.out.println(cs.name() + "/" + decoder.getClass().getName() + "/" + encoder.getClass().getName());
        System.out.println(decoder.averageCharsPerByte() + "/" + decoder.maxCharsPerByte()
            + "/" + encoder.averageBytesPerChar() + "/" + encoder.maxBytesPerChar()
            + "/" + Arrays.toString(encoder.replacement()));
        String text = "A😀あ\u0000";
        byte[] bytes = text.getBytes(cs);
        System.out.println(Arrays.toString(bytes));
        ByteArrayOutputStream stream = new ByteArrayOutputStream();
        OutputStreamWriter writer = new OutputStreamWriter(stream, cs);
        writer.write("A\ud83d");
        writer.flush();
        writer.write("\ude00あ\u0000");
        writer.close();
        InputStreamReader reader = new InputStreamReader(new ByteArrayInputStream(bytes), cs);
        int hash = 0;
        for (int unit; (unit = reader.read()) != -1;) hash = hash * 31 + unit;
        reader.close();
        System.out.println(hash + "/" + Arrays.equals(bytes, stream.toByteArray()));
        ByteBuffer readOnlyInput = ByteBuffer.wrap(bytes).asReadOnlyBuffer();
        try {
            decoder.decode(readOnlyInput, CharBuffer.allocate(4).asReadOnlyBuffer(), true);
            System.out.println("write succeeded");
        } catch (Throwable failure) {
            System.out.println(failure.getClass().getName() + "/" + readOnlyInput.position());
        }
        for (int capacity = 0; capacity <= 12; capacity++) {
            CharBuffer source = CharBuffer.wrap(text);
            ByteBuffer output = ByteBuffer.allocate(capacity);
            System.out.println(encoder.reset().encode(source, output, true).toString() + "/"
                + source.position() + "/" + output.position() + "/" + Arrays.hashCode(output.array()));
        }
        for (byte[] input : new byte[][] {
            bytes, {0,0,-2,-1,0,0,0,65}, {-1,-2,0,0,65,0,0,0},
            {0,0,-40,0}, {0,-40,0,0}, {-1,-1,-1,-1}, {0,0,0,65,0,0,-2,-1},
            {0,0,0}, {0,0,0,65,1}, {0,0,0,65,0,0}
        }) {
            for (int split = 0; split <= input.length; split++) {
                decode(cs, input, 4, split);
            }
            for (int limit = 0; limit < 4; limit++) decode(cs, input, limit, 0);
            for (CodingErrorAction action : new CodingErrorAction[]{CodingErrorAction.IGNORE, CodingErrorAction.REPLACE}) {
                decoder.reset().onMalformedInput(action).replaceWith("!");
                System.out.println(decoder.decode(ByteBuffer.wrap(input)).toString().hashCode());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        test(Charset.forName("UTF32"));
        test(Charset.forName("X-UTF-32BE"));
        test(Charset.forName("UTF_32LE"));
    }
}
