import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.MalformedInputException;
import java.nio.charset.StandardCharsets;
import java.nio.charset.UnmappableCharacterException;

public class CharsetDecoderProbe {
    public static void main(String[] args) {
        CharsetDecoder utf8 = StandardCharsets.UTF_8.newDecoder();
        System.out.println(metadata(utf8) + "/" + (utf8.charset() == StandardCharsets.UTF_8)
            + "/" + (utf8 != StandardCharsets.UTF_8.newDecoder()) + "/" + (utf8.reset() == utf8));
        decode("empty", utf8, data());
        byte[] text = bytes(0, 65, 0xf0, 0x9f, 0x98, 0x80, 66, 0);
        ByteBuffer window = ByteBuffer.wrap(text, 1, 6);
        window.mark();
        decode("heap range", utf8, window);
        window.reset();
        System.out.println("mark/" + window.position());
        decode("read-only slice", utf8, window.slice().asReadOnlyBuffer());
        decode("direct", utf8, direct(0, 65, 0xc3, 0xa9, 66, 0));
        int[][] malformed = {
            {65, 0xed, 0xa0, 0x80, 66}, {65, 0xed, 0xa0}, {65, 0xed, 0xa0, 66},
            {65, 0xf0, 0x9f, 0x92}, {65, 0xf4, 0x90, 0x80, 0x80, 66}, {65, 0xc0, 0xaf, 66},
            {65, 0xe0, 0x80, 66}, {65, 0xe1, 0x80, 66}
        };
        for (int[] sample : malformed) {
            decode("report", utf8, data(sample));
            decode("direct report", utf8, direct(sample));
        }
        System.out.println("actions/" + (utf8.malformedInputAction() == CodingErrorAction.REPORT)
            + "/" + (utf8.onMalformedInput(CodingErrorAction.REPLACE).replaceWith("*") == utf8)
            + "/" + utf8.malformedInputAction() + "/" + utf8.replacement());
        for (int[] sample : malformed) {
            decode("replace", utf8, data(sample));
        }
        utf8.onMalformedInput(CodingErrorAction.IGNORE);
        decode("ignore", utf8, data(65, 0xed, 0xa0, 0x80, 66));
        CharsetDecoder utf16 = StandardCharsets.UTF_16.newDecoder();
        System.out.println(metadata(utf16));
        decode("little-endian BOM", utf16, data(0xff, 0xfe, 65, 0, 0x3d, 0xd8, 0, 0xde));
        decode("big-endian BOM", utf16, data(0xfe, 0xff, 0, 65, 0xd8, 0, 0, 66));
        decode("short UTF-16", utf16.onMalformedInput(CodingErrorAction.REPLACE), data(0));
        CharsetDecoder big = StandardCharsets.UTF_16BE.newDecoder();
        System.out.println(metadata(big));
        decode("literal BOM", big, data(0xfe, 0xff, 0, 65));
        decode("short surrogate", big, data(0xd8, 0, 65));
        decode("unpaired low", big, data(0xdc, 0, 0, 65));
        decode("replace pair", big.onMalformedInput(CodingErrorAction.REPLACE), data(0xd8, 0, 0, 65, 0, 66));
        CharsetDecoder little = StandardCharsets.UTF_16LE.newDecoder();
        System.out.println(metadata(little));
        decode("fixed little-endian", little, data(65, 0, 66, 0));
        CharsetDecoder ascii = StandardCharsets.US_ASCII.newDecoder();
        System.out.println(metadata(ascii));
        decode("ASCII", ascii, data(65, 0xe9, 66));
        CharsetDecoder latin = StandardCharsets.ISO_8859_1.newDecoder();
        System.out.println(metadata(latin));
        decode("Latin-1", latin, data(65, 0xe9, 66));
        CharsetDecoder windows = Charset.forName("windows-1252").newDecoder();
        System.out.println(metadata(windows));
        decode("unmappable", windows, data(0x80, 0x81, 65));
        windows.onMalformedInput(CodingErrorAction.IGNORE);
        decode("still unmappable", windows, data(0x80, 0x8d, 65));
        decode("replace unmappable", windows.onUnmappableCharacter(CodingErrorAction.REPLACE), data(0x80, 0x8d, 65));
        decode("ignore unmappable", windows.onUnmappableCharacter(CodingErrorAction.IGNORE), data(0x80, 0x8d, 65));
        error(() -> utf8.onMalformedInput(null));
        error(() -> utf8.onUnmappableCharacter(null));
        error(() -> utf8.replaceWith(null));
        error(() -> utf8.replaceWith(""));
        error(() -> utf8.replaceWith("long"));
        error(() -> utf8.decode(null));
        error(() -> utf8.isCharsetDetected());
        error(() -> utf8.detectedCharset());
    }

    private static String metadata(CharsetDecoder decoder) {
        return decoder.getClass().getName() + "/" + decoder.averageCharsPerByte() + "/"
            + decoder.maxCharsPerByte() + "/" + decoder.malformedInputAction() + "/"
            + decoder.unmappableCharacterAction() + "/" + (int) decoder.replacement().charAt(0)
            + "/" + decoder.isAutoDetecting();
    }

    private static byte[] bytes(int... values) {
        byte[] result = new byte[values.length];
        for (int i = 0; i < values.length; i++) {
            result[i] = (byte) values[i];
        }
        return result;
    }

    private static ByteBuffer data(int... values) {
        return ByteBuffer.wrap(bytes(values));
    }

    private static ByteBuffer direct(int... values) {
        ByteBuffer result = ByteBuffer.allocateDirect(values.length + 2);
        result.put((byte) 0);
        result.put(bytes(values));
        result.flip();
        result.position(1);
        return result;
    }

    private static void decode(String label, CharsetDecoder decoder, ByteBuffer input) {
        try {
            CharBuffer decoded = decoder.decode(input);
            StringBuilder units = new StringBuilder();
            for (int i = 0; i < decoded.length(); i++) {
                units.append(Integer.toHexString(decoded.charAt(i))).append(',');
            }
            System.out.println(label + "/" + input.position() + "/" + decoded.position() + "/"
                + decoded.limit() + "/" + decoded.capacity() + "/" + decoded.toString() + "/" + units);
        } catch (CharacterCodingException error) {
            int length = error instanceof MalformedInputException
                ? ((MalformedInputException) error).getInputLength()
                : ((UnmappableCharacterException) error).getInputLength();
            System.out.println(label + "/" + input.position() + "/" + error.getClass().getSimpleName()
                + "/" + length + "/" + error.getMessage());
        }
    }

    private interface Call {
        void run() throws Exception;
    }

    private static void error(Call call) {
        try {
            call.run();
        } catch (Exception error) {
            System.out.println(error.getClass().getSimpleName() + "/" + error.getMessage());
        }
    }
}
