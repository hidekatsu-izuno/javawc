import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class SingleByteProbe {
    private static final String[] NAMES = {
        "IBM-Thai", "IBM00858", "IBM01140", "IBM01141", "IBM01142", "IBM01143",
        "IBM01144", "IBM01145", "IBM01146", "IBM01147", "IBM01148", "IBM01149",
        "IBM037", "IBM1026", "IBM1047", "IBM273", "IBM277", "IBM278",
        "IBM280", "IBM284", "IBM285", "IBM290", "IBM297", "IBM420",
        "IBM424", "IBM437", "IBM500", "IBM775", "IBM850", "IBM852",
        "IBM855", "IBM857", "IBM860", "IBM861", "IBM862", "IBM863",
        "IBM864", "IBM865", "IBM866", "IBM868", "IBM869", "IBM870",
        "IBM871", "IBM918", "ISO-8859-13", "ISO-8859-15", "ISO-8859-16", "ISO-8859-2",
        "ISO-8859-3", "ISO-8859-4", "ISO-8859-5", "ISO-8859-6", "ISO-8859-7", "ISO-8859-8",
        "ISO-8859-9", "JIS_X0201", "KOI8-R", "KOI8-U", "TIS-620", "windows-1250",
        "windows-1251", "windows-1252", "windows-1253", "windows-1254", "windows-1255", "windows-1256", "windows-1257",
        "windows-1258", "x-IBM1006", "x-IBM1025", "x-IBM1046", "x-IBM1097", "x-IBM1098",
        "x-IBM1112", "x-IBM1122", "x-IBM1123", "x-IBM1124", "x-IBM1129", "x-IBM1166",
        "x-IBM737", "x-IBM833", "x-IBM856", "x-IBM874", "x-IBM875", "x-IBM921",
        "x-IBM922", "x-MacArabic", "x-MacCentralEurope", "x-MacCroatian", "x-MacCyrillic", "x-MacDingbat",
        "x-MacGreek", "x-MacHebrew", "x-MacIceland", "x-MacRoman", "x-MacRomania", "x-MacSymbol",
        "x-MacThai", "x-MacTurkish", "x-MacUkraine", "x-iso-8859-11", "x-windows-874",
    };

    public static void main(String[] args) throws Exception {
        byte[] bytes = new byte[256];
        for (int i = 0; i < bytes.length; ++i) bytes[i] = (byte)i;
        char[] units = new char[65536];
        for (int i = 0; i < units.length; ++i) units[i] = (char)i;
        String bmp = new String(units);
        for (String name : NAMES) {
            if (!Charset.isSupported(name)) { System.out.println("missing " + name); continue; }
            Charset cs = Charset.forName(name);
            for (String alias : cs.aliases()) {
                if (Charset.forName(alias) != cs) System.out.println("alias " + alias);
            }
            String decoded = new String(bytes, cs);
            byte[] encoded = bmp.getBytes(cs);
            System.out.println(name + " " + cs.aliases().size() + " " + decoded.hashCode()
                + " " + Arrays.hashCode(encoded) + " " + Arrays.hashCode(decoded.getBytes(cs)));
            CharsetDecoder dec = cs.newDecoder();
            ByteBuffer input = ByteBuffer.wrap(bytes);
            CharBuffer dest = CharBuffer.allocate(256);
            CoderResult result = dec.decode(input, dest, true);
            System.out.println(result + " " + input.position() + " " + dest.position());
            CharsetEncoder enc = cs.newEncoder();
            CharBuffer chars = CharBuffer.wrap("A%\n\u0085\u20ac🌸");
            ByteBuffer out = ByteBuffer.allocate(8);
            System.out.println(enc.encode(chars, out, true) + " " + chars.position() + " " + out.position());
            InputStreamReader r = new InputStreamReader(new ByteArrayInputStream(bytes), cs);
            char[] read = new char[256];
            int n = r.read(read);
            ByteArrayOutputStream sink = new ByteArrayOutputStream();
            OutputStreamWriter w = new OutputStreamWriter(sink, cs);
            w.write(decoded);
            w.flush();
            System.out.println(r.getEncoding() + " " + w.getEncoding() + " " + n + " "
                + new String(read).hashCode() + " " + Arrays.hashCode(sink.toByteArray()));
        }
    }
}
