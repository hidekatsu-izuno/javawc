import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.Charset;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.CoderResult;
import java.nio.charset.CodingErrorAction;
import java.util.Arrays;

public final class CharsetEncoderProbe {
    private interface Action {
        void apply() throws Exception;
    }

    private static void call(Action action) {
        try {
            action.apply();
            System.out.println("ok");
        } catch (Exception error) {
            System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage());
        }
    }

    private static void step(CharsetEncoder encoder, CharBuffer input, ByteBuffer output, boolean last) {
        CoderResult result = encoder.encode(input, output, last);
        byte[] data = new byte[output.position()];
        for (int index = 0; index < data.length; ++index) {
            data[index] = output.get(index);
        }
        System.out.println(result + ":" + input.position() + ":" + output.position() + ":" + Arrays.toString(data));
    }

    public static void main(String[] ignored) {
        for (String name : new String[] {"UTF-8", "UTF-16", "UTF-16BE", "UTF-16LE", "US-ASCII", "ISO-8859-1", "windows-1252"}) {
            CharsetEncoder e = Charset.forName(name).newEncoder();
            System.out.println(e.getClass().getSimpleName() + ":" + e.charset().name() + ":"
                    + e.malformedInputAction() + ":" + e.unmappableCharacterAction() + ":"
                    + e.averageBytesPerChar() + ":" + e.maxBytesPerChar() + ":" + Arrays.toString(e.replacement()));
            step(e, CharBuffer.wrap("Aé€\uD834\uDD1E"), ByteBuffer.allocate(16), true);
        }
        CharsetEncoder utf8 = Charset.forName("UTF-8").newEncoder();
        CharBuffer text = CharBuffer.wrap(new char[] {'?', 'A', '\uD834', '\uDD1E', '!'}, 1, 3);
        ByteBuffer tiny = ByteBuffer.allocateDirect(4);
        tiny.position(2);
        step(utf8, text, tiny, false);
        step(utf8, text, ByteBuffer.allocate(4), true);
        System.out.println(utf8.flush(ByteBuffer.allocate(0)) == CoderResult.UNDERFLOW);
        call(() -> utf8.encode(CharBuffer.wrap("x"), ByteBuffer.allocate(2), false));
        System.out.println(utf8.reset() == utf8);
        step(utf8, CharBuffer.wrap("\uD800"), ByteBuffer.allocate(2), false);
        step(utf8, CharBuffer.wrap("\uD800"), ByteBuffer.allocate(2), true);
        call(() -> utf8.encode(CharBuffer.wrap("x"), ByteBuffer.allocate(2), false));

        CharsetEncoder ascii = Charset.forName("US-ASCII").newEncoder();
        ascii.onMalformedInput(CodingErrorAction.IGNORE).onUnmappableCharacter(CodingErrorAction.REPLACE);
        byte[] replace = {'!'};
        ascii.replaceWith(replace);
        replace[0] = 'a';
        ascii.replacement()[0] = 'b';
        step(ascii, CharBuffer.wrap("\uD800aé\uD834\uDD1E"), ByteBuffer.allocate(3), true);
        System.out.println(ascii.isLegalReplacement(new byte[] {'a'}) + ":" + ascii.isLegalReplacement(new byte[] {(byte) 0xff}));
        call(() -> ascii.replaceWith(new byte[0]));
        call(() -> ascii.replaceWith(new byte[] {(byte) 0xff}));
        call(() -> ascii.replaceWith(new byte[2]));
        call(() -> ascii.onUnmappableCharacter(null));

        CharsetEncoder utf16 = Charset.forName("UTF-16").newEncoder();
        CharBuffer letter = CharBuffer.wrap("x");
        step(utf16, letter, ByteBuffer.allocate(1), false);
        step(utf16, letter, ByteBuffer.allocate(2), false);
        step(utf16, letter, ByteBuffer.allocate(2), true);
        step(utf16.reset(), CharBuffer.wrap("x"), ByteBuffer.allocate(4), true);
        call(() -> {
            CharBuffer word = CharBuffer.wrap("日\uD834\uDD1E");
            ByteBuffer encoded = utf8.encode(word);
            byte[] data = new byte[encoded.remaining()];
            encoded.get(data);
            System.out.println(word.position() + ":" + encoded.capacity() + ":" + Arrays.toString(data));
        });
        call(() -> utf8.encode(CharBuffer.wrap("\uD800")));
        utf8.reset();
        CharBuffer canEncodeInput = CharBuffer.wrap(new char[] {'x', '\uD834', '\uDD1E', 'y'}, 1, 2);
        System.out.println(utf8.canEncode('x') + ":" + utf8.canEncode('\uD834') + ":"
                + utf8.canEncode(canEncodeInput) + ":" + canEncodeInput.position()
                + ":" + ascii.reset().canEncode("café") + ":" + ascii.canEncode(new StringBuilder("abc")));
        step(utf8, CharBuffer.wrap("a"), ByteBuffer.allocate(2), false);
        System.out.println(utf8.canEncode('x'));
        call(() -> utf8.canEncode("y"));

        CoderResult malformed = CoderResult.malformedForLength(2);
        CoderResult unmappable = CoderResult.unmappableForLength(9);
        System.out.println(malformed.isMalformed() + ":" + unmappable.isUnmappable() + ":"
                + malformed.isError() + ":" + CoderResult.OVERFLOW.isOverflow() + ":"
                + malformed.length() + ":" + (malformed == CoderResult.malformedForLength(2))
                + ":" + (unmappable == CoderResult.unmappableForLength(9)));
        call(malformed::throwException);
        call(unmappable::throwException);
        call(CoderResult.OVERFLOW::throwException);
        call(CoderResult.UNDERFLOW::throwException);
        call(CoderResult.UNDERFLOW::length);
        call(() -> CoderResult.unmappableForLength(0));
    }
}
