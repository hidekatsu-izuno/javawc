import java.text.Annotation;
import java.text.Normalizer;
import java.text.Normalizer.Form;

public class NormalizerProbe {
    static class Note extends Annotation {
        Note(Object value) { super(value); }
    }

    public static void main(String[] args) {
        for (Form form : Form.values()) {
            System.out.println(form.ordinal() + ":" + form.name() + ":" + (form == Form.valueOf(form.name())));
            for (String text : new String[] {"", "plain", "\u00e9", "e\u0301", "\uFB01", "\uFF21",
                    "\uAC00", "\u1100\u1161", "e\u0301\ud800\u00e9\udc00A\u030a",
                    "e\u0315\u0300", "\ud834\udd5e", "\ud83d\ude00"}) {
                String normalized = Normalizer.normalize(new StringBuilder(text), form);
                System.out.print(Normalizer.isNormalized(text, form) + ":" + Normalizer.isNormalized(normalized, form));
                for (int i = 0; i < normalized.length(); i++) System.out.print(" " + (int)normalized.charAt(i));
                System.out.println();
            }
        }
        try { Normalizer.normalize(null, Form.NFD); throw new AssertionError(); }
        catch (NullPointerException expected) { System.out.println("null input"); }
        try { Normalizer.isNormalized("", null); throw new AssertionError(); }
        catch (NullPointerException expected) { System.out.println("null form"); }

        String data = "note";
        Annotation value = new Annotation(data);
        System.out.println(value.getValue() == data);
        System.out.println(value.toString());
        System.out.println(new Annotation(null));
        System.out.println(new Note("subclass"));
    }
}
