import java.util.Locale;

public final class StringCaseProbe {
    private static void units(String text) {
        StringBuilder result = new StringBuilder();
        for (int i = 0; i < text.length(); i++) {
            if (i != 0) result.append(' ');
            result.append((int) text.charAt(i));
        }
        System.out.println(result);
    }

    public static void main(String[] args) {
        Locale turkish = new Locale("tr");
        Locale azeri = new Locale("az");
        Locale lithuanian = new Locale("lt");
        Locale thai = new Locale("th");
        String contractions = "I i \u0130 \u0131 I\u0307 I\u0323\u0307 I\u0301\u0307";
        String accents = "I\u0301 J\u0323\u0301 \u012e\u0301 \u00cc \u00cd \u0128 i\u0307 j\u0323\u0307";
        Locale previous = Locale.getDefault();
        Locale.setDefault(turkish);
        units(contractions.toLowerCase());
        units(contractions.toUpperCase());
        Locale.setDefault(previous);
        for (Locale locale : new Locale[] {Locale.ROOT, azeri, lithuanian}) {
            units(contractions.toLowerCase(locale));
            units(contractions.toUpperCase(locale));
            units(accents.toLowerCase(locale));
            units(accents.toUpperCase(locale));
        }

        String sigmas = "\u03a3 \u039f\u03a3 \u039f\u03a3\u0391 A\u03a3. a-\u03a3 B'\u03a3 "
            + "A\u0301\u03a3 A\u03a3\u0301B \u2160\u03a3 \u0345\u03a3 \u03a3\u0345";
        units(sigmas.toLowerCase(Locale.ROOT));
        units(("ไทย" + sigmas + "ภาษาทดสอบA\u03a3").toLowerCase(thai));
        units("gro\u00dfe \ufb03 \u0390 \u1f80 \ud801\udc28 \ud801\udd97".toUpperCase(Locale.ROOT));
        units("\ud801\udc00 \ud801\udd70 \u1c90 \ud800A\u03a3\uffff\udfffA".toLowerCase(Locale.ROOT));

        String unchanged = new String("ASCII");
        System.out.println(unchanged == unchanged.toUpperCase(Locale.ROOT));
        System.out.println("abc".equalsIgnoreCase("ABC") + " " + "abc".equalsIgnoreCase(null));
        System.out.println("i".equalsIgnoreCase("\u0130") + " " + "\u0131".equalsIgnoreCase("I")
            + " " + "\u00df".equalsIgnoreCase("SS") + " " + "\u00df".equalsIgnoreCase("\u1e9e"));
        System.out.println("\ud801\udc00".equalsIgnoreCase("\ud801\udc28")
            + " " + "\ud801\udc00".compareToIgnoreCase("\ud801\udc28"));
        System.out.println("ABC".compareToIgnoreCase("ab") + " " + "\u212a".compareToIgnoreCase("k"));
        System.out.println("tail-ABC".regionMatches(true, 5, "abc", 0, 3)
            + " " + "tail-ABC".regionMatches(5, "abc", 0, 3)
            + " " + "tail-ABC".regionMatches(false, 5, "ABC", 0, 3)
            + " " + "A".regionMatches(2, "B", 2, -1)
            + " " + "A".regionMatches(-1, "A", 0, -1));
        System.out.println("x\ud801\udc00y".regionMatches(true, 1, "\ud801\udc28", 0, 2)
            + " " + "x\ud801\udc00y".regionMatches(true, 1, "\ud801\udc28", 0, 1));
        System.out.println(Character.toUpperCase('\u00df') + " " + Character.toLowerCase(0x10400)
            + " " + Character.toTitleCase(0x01c6) + " " + Character.toUpperCase(-42));
        System.out.println(Character.isLowerCase('\u02b0') + " " + Character.isUpperCase(0x1c90)
            + " " + Character.isTitleCase('\u01c5') + " " + Character.isUpperCase(-42));
        printFailure(() -> "".toUpperCase((Locale) null));
        printFailure(() -> "A".compareToIgnoreCase(null));
        printFailure(() -> "A".regionMatches(true, -1, null, -1, -1));
    }

    private static void printFailure(Runnable action) {
        try {
            action.run();
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getName());
        }
    }
}
