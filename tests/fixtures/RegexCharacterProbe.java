import java.util.regex.Pattern;

public class RegexCharacterProbe {
    static final String[] INPUT = {
        "$", "_", "(", "\u0000", "\u0085", "A", "a", "\u01c5", "\u0301",
        "\u2163", "\u3007", "\u4e00", "\u0662", "\u200d", "\ud800", "\udfff",
        "\u1c89", "\u1c8a", "\ud801\udc00", "\ud839\udcd0", "\u007f", "\u0080", "\u03a9",
        "\ud83d\ude00", "\ud83e\udee9", "\ud83c\udffd", "\ud801\uddc0", "\uffff", "\ud805\udf40", "\ud80d\udc40", "\ud823\udd80"
    };

    static void check(String source) {
        Pattern p;
        try {
            p = Pattern.compile(source);
        } catch (java.util.regex.PatternSyntaxException e) {
            System.out.println(source + " " + e.getIndex() + " " + e.getDescription());
            return;
        }
        int bits = 0;
        for (String text : INPUT)
            bits = 2 * bits + (p.matcher(text).matches() ? 1 : 0);
        System.out.println(source + " " + bits);
    }

    public static void main(String[] args) {
        String[] edges = {"\u0085", "\u00a0", "\u1680", "\u180e", "\u2007", "\u2028",
                "\u2029", "\u202f", "\u3000", "\ufdcf", "\ufdd0", "\ufdef", "\ufdf0",
                "\ufffe", "\uffff", "\ud83f\udfff", "\udbff\udfff", "\ud800", "\udfff"};
        for (String family : new String[]{"Lower", "Upper", "Alpha", "Digit", "Alnum",
                "Punct", "Graph", "Print", "Blank", "Cntrl", "XDigit", "Space", "ASCII",
                "IsNoncharacter_Code_Point", "IsWhite_Space"}) {
            for (String mode : new String[]{"", "(?U)"}) {
                String expression = mode + "\\p{" + family + "}";
                Pattern pattern = Pattern.compile(expression);
                int hash = 0;
                for (int c = 0; c < 256; c++) {
                    hash = 31 * hash + (pattern.matcher(String.valueOf((char)c)).matches() ? 1 : 0);
                }
                for (String edge : edges) {
                    hash = 31 * hash + (pattern.matcher(edge).matches() ? 1 : 0);
                }
                System.out.println(expression + " " + hash);
            }
        }
        for (String name : new String[]{
            "javaJavaIdentifierStart", "javaJavaIdentifierPart", "javaUnicodeIdentifierStart",
            "javaUnicodeIdentifierPart", "javaIdentifierIgnorable", "javaMirrored",
            "javaIdeographic", "javaDefined", "javaLetterOrDigit", "javaWhitespace",
            "javaLowerCase", "javaUpperCase", "javaTitleCase", "javaAlphabetic",
            "C", "Cs", "Cn", "gc=Ll", "Lu", "LC", "LD", "L1", "all", "IsDigit",
            "IsAssigned", "IsWord", "IsAlphabetic", "IsIdeographic", "IsGreek", "sc=Latin",
            "InBasic_Latin", "blk=Latin-1 Supplement", "Block=Greek and Coptic",
            "InHighSurrogates", "InLow_Surrogates", "InSurrogates_Area",
            "IsLatn", "SCRIPT=Zzzz", "Iscommon", "IsInherited", "IsEmoji",
            "IsEmoji_Presentation", "IsEmoji_Modifier", "IsEmoji_Modifier_Base",
            "IsEmoji_Component", "IsExtended_Pictographic", "IsNoncharacter_Code_Point",
            "IsJoin_Control", "IsHex_Digit", "IsWhite_Space"
        }) check("\\p{" + name + "}");
        check("(?i)\\p{javaLowerCase}");
        check("(?i)\\p{Lu}");
        for (String name : new String[]{"InTodhri", "IsTodr", "IsTodhri", "blk=Missing", "Greek",
                "InAhom", "InEgyptian_Hieroglyph_Format_Controls", "InTangut_Supplement"}) {
            check("\\p{" + name + "}");
        }
        check("(?U)\\d");
        check("(?U)\\w");
        check("(?U)\\b.\\b");
        check("[\\p{C}&&\\P{Cs}]");
    }
}
