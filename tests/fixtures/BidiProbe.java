import java.text.Bidi;
import java.text.MessageFormat;

public class BidiProbe {
    static void show(Bidi b) {
        System.out.println(b.getLength() + "/" + b.getBaseLevel() + "/" + b.baseIsLeftToRight()
                + "/" + b.isMixed() + "/" + b.isLeftToRight() + "/" + b.isRightToLeft());
        for (int i = -1; i <= b.getLength(); i++) System.out.print(b.getLevelAt(i));
        System.out.println();
        for (int i = 0; i < b.getRunCount(); i++)
            System.out.println(b.getRunStart(i) + "-" + b.getRunLimit(i) + "/" + b.getRunLevel(i));
    }
    public static void main(String[] args) {
        String text = "abc אבג 12🙂";
        Bidi mixed = new Bidi(text, Bidi.DIRECTION_DEFAULT_LEFT_TO_RIGHT);
        show(mixed);
        System.out.println(mixed.toString());
        show(mixed.createLineBidi(1, 8));
        show(mixed.createLineBidi(4, 7));
        show(new Bidi("", 1));
        show(new Bidi("...", -1));
        show(new Bidi("سلام xyz", -2));
        show(new Bidi("abc", 1));
        show(new Bidi(new MessageFormat("{0}").formatToCharacterIterator(new Object[]{"abc אב"})));
        show(new Bidi(text.toCharArray(), 4, null, 0, 3, -1));
        show(new Bidi("!abcd".toCharArray(), 1, new byte[]{0,0,-1,-1,0}, 1, 4, 0));
        System.out.println(Bidi.requiresBidi(text.toCharArray(), 0, 4));
        System.out.println(Bidi.requiresBidi(text.toCharArray(), 4, 7));
        Object[] objects = {"a","b","c","d","e","f"};
        Bidi.reorderVisually(new byte[]{0,1,2,2,1}, 1, objects, 1, 4);
        for (Object o : objects) System.out.print(o);
        System.out.println();
        try { mixed.createLineBidi(1, 1); } catch (IllegalArgumentException ok) { System.out.println("empty"); }
        try { Bidi.requiresBidi(new char[2], -1, 1); } catch (IllegalArgumentException ok) { System.out.println("range"); }
        try { new Bidi((String)null, 0); } catch (IllegalArgumentException ok) { System.out.println("null"); }
    }
}
