import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class CharsetConvenienceProbe {
    private static ByteBuffer bytes(int... values) {
        ByteBuffer result = ByteBuffer.allocateDirect(values.length);
        for (int value : values) result.put((byte) value);
        result.flip();
        return result;
    }

    private static void decode(String label, Charset charset, ByteBuffer source) {
        int limit = source.limit();
        CharBuffer result = charset.decode(source);
        StringBuilder text = new StringBuilder();
        for (int i = result.position(); i < result.limit(); i++) {
            if (i != 0) text.append(',');
            text.append((int) result.get(i));
        }
        System.out.println(label + "=" + text + "," + source.position() + "," +
                (source.position() == limit) + "," + result.position());
    }

    private static String numbers(ByteBuffer buffer) {
        StringBuilder text = new StringBuilder();
        for (int i = buffer.position(); i < buffer.limit(); i++) {
            if (i != 0) text.append(',');
            text.append(buffer.get(i) & 255);
        }
        return text.toString();
    }

    public static void main(String[] args) {
        ByteBuffer window = bytes(0, 65, 0xed, 0xa0, 0x80, 66, 0);
        window.position(1).limit(6);
        ByteBuffer readOnly = window.asReadOnlyBuffer();
        readOnly.mark();
        decode("replacement", StandardCharsets.UTF_8, readOnly);
        readOnly.reset();
        System.out.println("preserved=" + readOnly.position() + "," + window.position());
        decode("unmappable", Charset.forName("windows-1252"), bytes(0x80, 0x81, 0x41));
        decode("bom", StandardCharsets.UTF_16, bytes(0xff, 0xfe, 65, 0, 0x3d, 0xd8, 0, 0xde));
        decode("empty", StandardCharsets.UTF_8, bytes());

        char[] raw = {'X', 'A', '\u00e9', '\ud800', 'B', 'Y'};
        CharBuffer characters = CharBuffer.wrap(raw, 1, 4).asReadOnlyBuffer();
        ByteBuffer encoded = StandardCharsets.US_ASCII.encode(characters);
        System.out.println("encode-buffer=" + numbers(encoded) + "," + characters.position() +
                "," + encoded.position());
        System.out.println("encode-string=" + numbers(StandardCharsets.UTF_8.encode("A\u00e9\ud83d\ude00")));
        System.out.println("encode-bom=" + numbers(StandardCharsets.UTF_16.encode("A")));
        System.out.println("encode-empty=" + StandardCharsets.UTF_16.encode("").remaining());
        try {
            StandardCharsets.UTF_8.encode((String) null);
        } catch (NullPointerException e) {
            System.out.println("null=" + e.getClass().getSimpleName());
        }
    }
}
