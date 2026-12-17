import java.lang.Character.UnicodeBlock;

public class UnicodeBlockProbe {
    public static void main(String[] args) {
        if (UnicodeBlock.of('A') != UnicodeBlock.BASIC_LATIN) throw new AssertionError();
        Character.Subset latin = UnicodeBlock.forName("basicLatin");
        if (latin != UnicodeBlock.BASIC_LATIN || !latin.equals(UnicodeBlock.of(0))) {
            throw new AssertionError();
        }
        for (String name : new String[] {"Basic Latin", "BASIC_LATIN", "Latin-1Supplement",
                "Greek", "Greek and Coptic", "Cyrillic Supplementary", "Cyrillic Supplement",
                "Surrogates_Area", "Emoticons", "hiragana"}) {
            System.out.println(UnicodeBlock.forName(name).toString());
        }
        for (int cp : new int[] {0x7f, 0x80, 0x378, 0x2fe0, 0x3042, 0x30ab, 0x4e00, 0xd800,
                0xdb80, 0xdc00, 0xe000, 0x1f600, 0x10ffff}) {
            UnicodeBlock block = UnicodeBlock.of(cp);
            if (block != null && UnicodeBlock.forName(block.toString()) != block) {
                throw new AssertionError(block.toString());
            }
            System.out.println(String.valueOf(block));
        }
        for (int cp : new int[] {-1, 0x110000}) {
            try { UnicodeBlock.of(cp); } catch (IllegalArgumentException e) { System.out.println("range"); }
        }
        try { UnicodeBlock.forName(null); } catch (NullPointerException e) { System.out.println("null"); }
        try { UnicodeBlock.forName("Basic-Latin"); } catch (IllegalArgumentException e) { System.out.println("invalid"); }
        System.out.println("new=" + UnicodeBlock.of(0x105c0));
        try {
            System.out.println("alias=" + UnicodeBlock.forName("Todhri"));
        } catch (IllegalArgumentException e) {
            System.out.println("alias=unavailable");
        }
    }
}
