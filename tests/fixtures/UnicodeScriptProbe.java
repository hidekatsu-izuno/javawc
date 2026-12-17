import java.lang.Character.UnicodeScript;

public class UnicodeScriptProbe {
    public static void main(String[] args) {
        for (int cp : new int[] {0, 'A', 0x301, 0x3a3, 0x400, 0x600, 0x3042, 0x30ab,
                0x4e00, 0xac00, 0xd800, 0xe000, 0x10400, 0x1f600, 0x10ffff}) {
            UnicodeScript script = UnicodeScript.of(cp);
            System.out.println(script.name());
            if (UnicodeScript.valueOf(script.name()) != script) throw new AssertionError();
        }
        if (UnicodeScript.of('A') != UnicodeScript.LATIN) throw new AssertionError();
        for (String alias : new String[] {"Latn", "grEk", "old_italic", "Zinh", "zzzz", "Hani"}) {
            System.out.println(UnicodeScript.forName(alias));
        }
        try { UnicodeScript.forName("Old Italic"); } catch (IllegalArgumentException e) { System.out.println("space"); }
        try { UnicodeScript.forName(null); } catch (NullPointerException e) { System.out.println("null"); }
        for (int cp : new int[] {-1, 0x110000}) {
            try { UnicodeScript.of(cp); } catch (IllegalArgumentException e) { System.out.println("range"); }
        }
        UnicodeScript[] scripts = UnicodeScript.values();
        if (scripts[scripts.length - 1] != UnicodeScript.UNKNOWN) throw new AssertionError();
        for (int i = 0; i < scripts.length; i++) {
            if (scripts[i].ordinal() != i || UnicodeScript.forName(scripts[i].name()) != scripts[i])
                throw new AssertionError(scripts[i].name());
        }
        scripts[0] = null;
        if (UnicodeScript.values()[0] != UnicodeScript.COMMON) throw new AssertionError();
        System.out.println("count=" + scripts.length);
        System.out.println("new=" + UnicodeScript.of(0x105c0));
    }
}
