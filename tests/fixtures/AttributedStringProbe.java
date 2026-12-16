import java.text.Annotation;
import java.text.AttributedCharacterIterator;
import java.text.AttributedCharacterIterator.Attribute;
import java.text.AttributedString;
import java.util.Collections;
import java.util.HashMap;

public class AttributedStringProbe {
    static final Attribute LANG = Attribute.LANGUAGE;
    static final Attribute READ = Attribute.READING;
    static void display(AttributedCharacterIterator it) {
        System.out.println(it.getBeginIndex() + "/" + it.getEndIndex() + "/" + it.getAllAttributeKeys().size());
        for (int i = it.getBeginIndex(); i < it.getEndIndex(); i++) {
            it.setIndex(i);
            System.out.println(i + ":" + (int)it.current() + ":" + it.getAttribute(LANG) + ":" + it.getAttributes().get(READ)
                + ":" + it.getRunStart() + "-" + it.getRunLimit()
                + ":" + it.getRunStart(LANG) + "-" + it.getRunLimit(LANG)
                + ":" + it.getRunStart(Collections.singleton(READ)) + "-" + it.getRunLimit(Collections.singleton(READ)));
        }
    }
    public static void main(String[] args) {
        HashMap<Attribute,Object> attributes = new HashMap<>();
        attributes.put(LANG, "en");
        AttributedString text = new AttributedString("a🙂xyz", attributes);
        attributes.clear();
        text.addAttribute(READ, "test", 1, 4);
        attributes.put(LANG, "ja");
        text.addAttributes(attributes, 3, 5);
        AttributedCharacterIterator it = text.getIterator();
        display(it);
        display(text.getIterator(null, 1, 5));
        display(new AttributedString(text.getIterator()).getIterator());
        display(new AttributedString(text.getIterator(), 1, 5).getIterator());
        display(new AttributedString(text.getIterator(), 1, 5, new Attribute[]{LANG}).getIterator());
        AttributedCharacterIterator clone = (AttributedCharacterIterator) it.clone();
        clone.first();
        System.out.println(it.getIndex() + ":" + clone.getIndex());
        AttributedString marked = new AttributedString("abc");
        marked.addAttribute(Attribute.INPUT_METHOD_SEGMENT, new Annotation("whole"));
        System.out.println(marked.getIterator(null, 0, 2).getAttributes().size());
        System.out.println(marked.getIterator().getAttributes().size());
        System.out.println(Attribute.INPUT_METHOD_SEGMENT);
        try { marked.getIterator(null, 2, 1); } catch (IllegalArgumentException ok) { System.out.println("range"); }
        try { marked.addAttribute(LANG, "en", 2, 2); } catch (IllegalArgumentException ok) { System.out.println("empty"); }
        try { marked.addAttribute(null, "x"); } catch (NullPointerException ok) { System.out.println("null"); }
    }
}
