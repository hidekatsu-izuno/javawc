import javax.annotation.processing.Completion;
import javax.annotation.processing.Completions;
import javax.lang.model.SourceVersion;
import javax.lang.model.element.ElementKind;
import javax.lang.model.type.TypeKind;
import javax.tools.Diagnostic;

public class SourceVersionProbe {
    enum Message {
        FIRST { @Override public String toString() { return "first"; } },
        SECOND { @Override public String toString() { return "second"; } }
    }

    enum Other { VALUE }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) {
        System.out.println(System.getProperty("javawc.probe.key", "default"));
        System.out.println(SourceVersion.latest());
        System.out.println(SourceVersion.latestSupported());
        System.out.println(SourceVersion.valueOf("RELEASE_8").ordinal());
        System.out.println(SourceVersion.isKeyword("_"));
        System.out.println(SourceVersion.isKeyword("var"));
        System.out.println(SourceVersion.isIdentifier(new StringBuilder("value")));
        System.out.println(SourceVersion.isIdentifier("\uD801\uDC00"));
        System.out.println(SourceVersion.isIdentifier("\uD800"));
        System.out.println(SourceVersion.isIdentifier("\uD83D\uDE00"));
        System.out.println(SourceVersion.isIdentifier("€x\u0007"));
        System.out.println(SourceVersion.isIdentifier("\u1C89"));
        System.out.println(SourceVersion.isName("a.b"));
        System.out.println(SourceVersion.isName(".a"));
        System.out.println(SourceVersion.isName("a."));
        System.out.println(SourceVersion.isName("a..b"));
        System.out.println(SourceVersion.isName("class.a"));
        System.out.println(SourceVersion.isName("a._"));
        Completion completion = Completions.of("value", "message");
        System.out.println(completion.getValue() + ":" + completion.getMessage());
        System.out.println(Diagnostic.Kind.valueOf("WARNING"));
        System.out.println(TypeKind.INT.isPrimitive());
        System.out.println(ElementKind.CLASS.isClass());
        System.out.println(Enum.valueOf(Message.class, "SECOND") == Message.SECOND);
        System.out.println(Message.FIRST.compareTo(Message.SECOND));
        try {
            ((Enum) Message.FIRST).compareTo(Other.VALUE);
        } catch (ClassCastException expected) {
            System.out.println("different declaring classes");
        }
        try {
            Enum.valueOf(Message.class, "second");
        } catch (IllegalArgumentException expected) {
            System.out.println("missing constant");
        }
        try {
            Enum.valueOf(Message.class, null);
        } catch (NullPointerException expected) {
            System.out.println("null constant name");
        }
    }
}
