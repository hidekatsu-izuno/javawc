import java.nio.charset.Charset;
import java.util.SortedMap;

public class CharsetRegistryProbe {
    public static void main(String[] args) {
        SortedMap<String, Charset> all = Charset.availableCharsets();
        System.out.println("order " + (all.comparator() == String.CASE_INSENSITIVE_ORDER));
        System.out.println("compare " + all.comparator().compare("K", "K") + " "
                + all.comparator().compare("A", "z") + " "
                + (all.comparator() == Charset.availableCharsets().comparator()));
        System.out.println("aliases as keys " + all.containsKey("UTF8"));
        String[] names = {"Big5", "EUC-JP", "EUC-KR", "GB18030", "GBK", "IBM866",
                "ISO-2022-JP", "ISO-8859-1", "ISO-8859-2", "ISO-8859-3", "ISO-8859-4",
                "ISO-8859-5", "ISO-8859-6", "ISO-8859-7", "ISO-8859-8", "ISO-8859-13",
                "ISO-8859-15", "ISO-8859-16", "KOI8-R", "KOI8-U", "Shift_JIS",
                "US-ASCII", "UTF-8", "UTF-16", "UTF-16BE", "UTF-16LE",
                "UTF-32", "UTF-32BE", "UTF-32LE",
                "windows-1250", "windows-1251", "windows-1252", "windows-1253",
                "windows-1254", "windows-1255", "windows-1256", "windows-1257",
                "windows-1258", "x-MacCyrillic", "x-MacRoman", "x-windows-874"};
        for (String name : names) {
            Charset entry = all.get(name.toLowerCase(java.util.Locale.ROOT));
            if (entry == null) {
                System.out.println("missing " + name);
                continue;
            }
            String sample = "AB09";
            if (!sample.equals(new String(sample.getBytes(entry), entry))) {
                throw new AssertionError(name);
            }
            int count = 0;
            for (String alias : entry.aliases()) {
                if (Charset.forName(alias) != entry) System.out.println("different " + alias);
                count++;
            }
            System.out.println(entry.name() + " " + count + " " + (Charset.forName(name) == entry));
        }
        // These cached Charset objects carry IDs outside the single-byte table.
        for (String name : new String[]{"ISO-2022-JP", "ISO-2022-KR", "x-IBM930", "x-IBM300",
                "x-ISCII91", "CESU-8", "x-UTF-16LE-BOM", "X-UTF-32BE-BOM", "X-UTF-32LE-BOM",
                "x-EUC-TW", "x-IBM964"}) {
            Charset cs = all.get(name);
            byte[] data = "A日한中अ\ud840\udc86".getBytes(cs);
            System.out.println(name + " " + java.util.Arrays.hashCode(data) + " "
                + new String(data, 0, data.length, cs).hashCode());
        }
        System.out.println("default " + Charset.isSupported("default"));
        System.out.println("ibm1252 " + Charset.isSupported("ibm1252"));
        System.out.println("encoding " + new String(new byte[] {(byte) 0x80}, Charset.forName("cp819")).charAt(0)
                + " " + new String(new byte[] {(byte) 0x80}, Charset.forName("cp367")).charAt(0));
        try {
            all.clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("read-only");
        }
    }
}
