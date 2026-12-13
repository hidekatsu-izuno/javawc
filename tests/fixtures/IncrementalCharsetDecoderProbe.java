import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;

public final class IncrementalCharsetDecoderProbe {
    private static ByteBuffer input(boolean direct, int... bytes) {
        ByteBuffer buffer = direct ? ByteBuffer.allocateDirect(bytes.length) : ByteBuffer.allocate(bytes.length);
        for (int value : bytes) {
            buffer.put((byte) value);
        }
        buffer.flip();
        return direct ? buffer.asReadOnlyBuffer() : buffer;
    }

    private static void decode(String label, CharsetDecoder decoder, ByteBuffer input,
                               CharBuffer output, boolean last) {
        String result;
        try {
            result = decoder.decode(input, output, last).toString();
        } catch (Throwable failure) {
            result = failure.getClass().getName() + "/" + failure.getMessage();
            if (failure.getCause() != null) {
                result += "/" + failure.getCause().getClass().getName();
            }
        }
        StringBuilder units = new StringBuilder();
        for (int index = 0; index < output.position(); index++) {
            units.append(Integer.toHexString(output.get(index))).append(',');
        }
        System.out.println(label + "|" + result + "|" + input.position() + "|" + output.position() + "|" + units);
    }

    private static void flush(String label, CharsetDecoder decoder) {
        try {
            System.out.println(label + "|" + decoder.flush(CharBuffer.allocate(1)));
        } catch (IllegalStateException failure) {
            System.out.println(label + "|" + failure.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        CharsetDecoder decoder = StandardCharsets.UTF_8.newDecoder();
        flush("reset-flush", decoder);
        decode("partial", decoder, input(false, 0x41, 0xe2, 0x82), CharBuffer.allocate(5), false);
        flush("coding-flush", decoder);

        ByteBuffer emoji = input(true, 0xe2, 0x82, 0xac, 0xf0, 0x9f, 0x99, 0x82, 0x21);
        CharBuffer view = CharBuffer.wrap(new char[3]);
        view.position(1);
        view.limit(2);
        decode("first", decoder, emoji, view.slice(), true);
        System.out.println("slice-backing|" + Integer.toHexString(view.array()[1]));
        decode("overflow-pair", decoder, emoji, CharBuffer.allocate(1), true);
        decode("resume", decoder, emoji, CharBuffer.allocate(3), true);
        decode("end-to-coding", decoder, input(false, 0x41), CharBuffer.allocate(1), false);
        flush("end-flush", decoder);
        flush("flushed-twice", decoder);
        decode("flushed-to-end", decoder, input(false, 0x41), CharBuffer.allocate(1), true);
        checkErrors(decoder);
        checkOtherCharsets();
        checkBulkWindows();
        System.out.println("one-shot|" + decoder.decode(input(false, 0x41)));
        decode("one-shot-flushed", decoder, input(false, 0x42), CharBuffer.allocate(1), true);
        decoder.reset();
        System.out.println("one-shot-empty|" + decoder.decode(input(false)).remaining());
        decode("empty-leaves-state", decoder, input(false, 0x42), CharBuffer.allocate(1), true);
    }

    private static void checkErrors(CharsetDecoder d) {
        decode("incomplete-end", d.reset(), input(false, 0xf0, 0x9f, 0x99), CharBuffer.allocate(2), true);
        decode("invalid-third-full", d.reset(), input(false, 0xe2, 0x82, 0x41), CharBuffer.allocate(0), true);
        decode("invalid-second-full", d.reset(), input(true, 0xe2, 0x41, 0x82), CharBuffer.allocate(0), true);
        decode("invalid-fourth-full", d.reset(), input(false, 0xf0, 0x9f, 0x99, 0x41), CharBuffer.allocate(1), true);
        decode("invalid-third", d.reset(), input(false, 0xe2, 0x82, 0x41), CharBuffer.allocate(3), true);
        decode("surrogate", d.reset(), input(false, 0xed, 0xa0, 0x80), CharBuffer.allocate(3), true);
        decode("readonly-valid", d.reset(), input(true, 0xc2, 0xa2), CharBuffer.allocate(2).asReadOnlyBuffer(), true);

        d.onMalformedInput(CodingErrorAction.REPLACE).replaceWith("?");
        ByteBuffer invalid = input(false, 0xff, 0x41);
        decode("replacement-full", d.reset(), invalid, CharBuffer.allocate(0), true);
        decode("replacement-resume", d, invalid, CharBuffer.allocate(2), true);
        decode("readonly-replace", d.reset(), input(false, 0xff), CharBuffer.allocate(2).asReadOnlyBuffer(), true);
        d.onMalformedInput(CodingErrorAction.IGNORE);
        decode("ignored", d.reset(), input(false, 0xff, 0xfe), CharBuffer.allocate(0), true);
    }

    private static void checkBulkWindows() {
        byte[] bytes = new byte[39];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) ('A' + i % 26);
        bytes[18] = (byte) 0x81;
        bytes[36] = (byte) 0xc3;
        bytes[37] = (byte) 0xa9;
        for (Charset charset : new Charset[]{StandardCharsets.UTF_8, StandardCharsets.US_ASCII,
                StandardCharsets.ISO_8859_1, Charset.forName("windows-1252")}) {
            CharsetDecoder decoder = charset.newDecoder();
            for (int size : new int[]{15, 16, 17, 18, 40}) {
                ByteBuffer input = ByteBuffer.wrap(bytes, 1, 37);
                decode("bulk-" + charset.name() + "-" + size, decoder.reset(), input,
                        CharBuffer.allocate(size), false);
            }
            decoder.onMalformedInput(CodingErrorAction.REPLACE)
                    .onUnmappableCharacter(CodingErrorAction.REPLACE).replaceWith("!");
            ByteBuffer input = ByteBuffer.wrap(bytes, 1, 37).asReadOnlyBuffer();
            decode("bulk-replace", decoder.reset(), input, CharBuffer.allocate(35), false);
            decode("bulk-resume", decoder, input, CharBuffer.allocate(4), true);
            decode("bulk-readonly", decoder.reset(), ByteBuffer.wrap(bytes),
                    CharBuffer.allocate(40).asReadOnlyBuffer(), true);
        }
    }

    private static void checkOtherCharsets() {
        CharsetDecoder utf16 = StandardCharsets.UTF_16.newDecoder();
        ByteBuffer bom = input(false, 0xff, 0xfe, 0x41, 0);
        decode("bom-no-space", utf16, bom, CharBuffer.allocate(0), false);
        decode("bom-resume", utf16, bom, CharBuffer.allocate(1), false);
        decode("endian-retained", utf16, input(false, 0x42, 0), CharBuffer.allocate(1), true);
        decode("endian-reset", utf16.reset(), input(false, 0, 0x43), CharBuffer.allocate(1), true);
        decode("split-surrogate", utf16.reset(), input(false, 0xd8, 0, 0xdc), CharBuffer.allocate(2), false);
        decode("bad-surrogate", utf16, input(false, 0xd8, 0, 0, 0x41), CharBuffer.allocate(0), true);
        decode("fixed-bom-kept", StandardCharsets.UTF_16LE.newDecoder(),
                input(false, 0xff, 0xfe, 0x44, 0), CharBuffer.allocate(2), true);

        CharsetDecoder ascii = StandardCharsets.US_ASCII.newDecoder();
        decode("ascii-full-works-array", ascii, input(false, 0xdb), CharBuffer.allocate(0), true);
        decode("ascii-full-direct", ascii.reset(), input(true, 0xdb), CharBuffer.allocate(0), true);
        decode("ascii-malformed", ascii.reset(), input(false, 0x41, 0xdb), CharBuffer.allocate(3), true);
        CharsetDecoder single = Charset.forName("windows-1252").newDecoder();
        decode("unmappable", single, input(false, 0x80, 0x81), CharBuffer.allocate(2), true);
        decode("unmappable-direct", single.reset(), input(true, 0x81), CharBuffer.allocate(0), true);
        single.onUnmappableCharacter(CodingErrorAction.REPLACE).replaceWith("!");
        decode("unmappable-replace", single.reset(), input(false, 0x80, 0x81), CharBuffer.allocate(2), true);
        decode("latin1", StandardCharsets.ISO_8859_1.newDecoder(), input(false, 0xdb), CharBuffer.allocate(1), true);
    }
}
