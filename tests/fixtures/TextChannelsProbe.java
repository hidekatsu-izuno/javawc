import java.io.*;
import java.nio.channels.*;
import java.nio.charset.*;
import static java.nio.charset.StandardCharsets.*;

public final class TextChannelsProbe {
    static ReadableByteChannel source(byte[] bytes) {
        return Channels.newChannel(new ByteArrayInputStream(bytes));
    }

    static String text(Reader r) throws Exception {
        StringBuilder result = new StringBuilder();
        int c;
        while ((c = r.read()) >= 0) result.append((char) c);
        r.close();
        return result.toString();
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        WritableByteChannel sink = Channels.newChannel(output);
        Writer w = Channels.newWriter(sink, "UTF-8");
        w.write("aあ");
        w.write(0xd83d);
        w.write(0xde03);
        w.flush();
        System.out.println(output.size());
        w.close();
        System.out.println(sink.isOpen());
        ReadableByteChannel in = source(output.toByteArray());
        System.out.println(text(Channels.newReader(in, "UTF-8")));
        System.out.println(in.isOpen());

        output.reset();
        CharsetEncoder enc = US_ASCII.newEncoder().onUnmappableCharacter(CodingErrorAction.REPLACE);
        w = Channels.newWriter(Channels.newChannel(output), enc, 8);
        w.write("abcdefghij");
        System.out.println(output.size());
        w.write("あ");
        w.close();
        System.out.println(output.toString("US-ASCII"));

        byte[] input = new byte[35];
        for (int i = 0; i < 31; ++i) input[i] = 'x';
        input[31] = (byte) 0xe3;
        input[32] = (byte) 0x81;
        input[33] = (byte) 0x82;
        input[34] = (byte) 0xff;
        CharsetDecoder dec = UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPLACE).replaceWith("?");
        ByteArrayInputStream bytes = new ByteArrayInputStream(input);
        Reader reader = Channels.newReader(Channels.newChannel(bytes), dec, 6);
        System.out.println(reader.read() + ":" + bytes.available());
        System.out.println(text(reader));

        try { Channels.newReader(source(new byte[] {-1}), "UTF-8").read(); }
        catch (MalformedInputException expected) { System.out.println("malformed"); }
        try { Channels.newWriter(Channels.newChannel(output), "US-ASCII").write("あ"); }
        catch (UnmappableCharacterException expected) { System.out.println("unmappable"); }
        try { Channels.newReader(null, "UTF-8"); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
        try { Channels.newReader(in, (CharsetDecoder) null, -1); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
        try { Channels.newWriter(sink, (CharsetEncoder) null, -1); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
        try { Channels.newWriter(sink, (String) null); }
        catch (NullPointerException expected) { System.out.println(expected.getMessage()); }
    }
}
