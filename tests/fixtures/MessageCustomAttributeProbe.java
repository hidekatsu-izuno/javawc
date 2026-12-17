import java.text.*;
import java.util.*;

public class MessageCustomAttributeProbe {
    static class Key extends AttributedCharacterIterator.Attribute {
        Key(String name) { super(name); }
    }
    static final Key KEY = new Key("key");
    static final Object TOKEN = new Object();
    static final MessageFormat.Field ARG = MessageFormat.Field.ARGUMENT;
    static final NumberFormat.Field INT = NumberFormat.Field.INTEGER;
    // Exercise dispatch to application code as well as the runtime's StringCursor.
    static class Wrapped implements AttributedCharacterIterator {
        private final AttributedCharacterIterator it;
        Wrapped(AttributedCharacterIterator it) { this.it = it; }
        public char first() { return it.first(); }
        public char last() { return it.last(); }
        public char current() { return it.current(); }
        public char next() { return it.next(); }
        public char previous() { return it.previous(); }
        public char setIndex(int i) { return it.setIndex(i); }
        public int getIndex() { return it.getIndex(); }
        public int getBeginIndex() { return it.getBeginIndex(); }
        public int getEndIndex() { return it.getEndIndex(); }
        public int getRunStart() { return it.getRunStart(); }
        public int getRunLimit() { return it.getRunLimit(); }
        public int getRunStart(Attribute key) { return it.getRunStart(key); }
        public int getRunLimit(Attribute key) { return it.getRunLimit(key); }
        public int getRunStart(Set<? extends Attribute> keys) { return it.getRunStart(keys); }
        public int getRunLimit(Set<? extends Attribute> keys) { return it.getRunLimit(keys); }
        public Set<Attribute> getAllAttributeKeys() { return it.getAllAttributeKeys(); }
        public Object getAttribute(Attribute key) { return it.getAttribute(key); }
        public Map<Attribute,Object> getAttributes() { return it.getAttributes(); }
        public Object clone() { return new Wrapped((AttributedCharacterIterator)it.clone()); }
    }
    static class Custom extends Format {
        AttributedString last;
        public StringBuffer format(Object value, StringBuffer out, FieldPosition pos) {
            return out.append("unused");
        }
        public Object parseObject(String text, ParsePosition pos) { return null; }
        public AttributedCharacterIterator formatToCharacterIterator(Object value) {
            if (last != null) last.addAttribute(KEY, "mutated");
            if (value.equals("empty")) return new AttributedString("").getIterator();
            if (value.equals("same")) {
                last = new AttributedString("ab");
                last.addAttribute(KEY, TOKEN);
                return last.getIterator();
            }
            if (value.equals("annotation")) {
                last = new AttributedString("[xyz]");
                last.addAttribute(KEY, new Annotation(TOKEN), 1, 4);
                last.addAttribute(INT, new Annotation("partial"), 0, 3);
                return new Wrapped(last.getIterator(null, 1, 4));
            }
            last = new AttributedString("[a🌸b]");
            last.addAttribute(ARG, 77);
            last.addAttribute(KEY, TOKEN, 1, 4);
            last.addAttribute(INT, "custom", 2, 5);
            last.addAttribute(AttributedCharacterIterator.Attribute.LANGUAGE, Locale.US, 1, 5);
            return new Wrapped(last.getIterator(null, 1, 5));
        }
    }
    public static void main(String[] args) {
        MessageFormat m = new MessageFormat("🌟{1}:{0,number,000}{1}{2}!", Locale.US);
        Custom f = new Custom();
        m.setFormatByArgumentIndex(1, f);
        m.setFormatByArgumentIndex(2, f);
        AttributedCharacterIterator it = m.formatToCharacterIterator(new Object[]{12, "text", "empty"});
        f.last.addAttribute(KEY, "changed");
        System.out.println(it.getAllAttributeKeys().size() + " " + it.getAllAttributeKeys().contains(KEY));
        Set<AttributedCharacterIterator.Attribute> keys = new HashSet<>();
        keys.add(INT);
        keys.add(KEY);
        for (char ch = it.first(); ch != CharacterIterator.DONE; ch = it.next()) {
            Object n = it.getAttribute(INT);
            System.out.println(it.getIndex()+" "+(int)ch+" "+it.getAttribute(ARG)+" "
                +(it.getAttribute(KEY)==TOKEN)+" "+(n==INT?"int":n)+" "+it.getAttributes().size()
                +" "+it.getRunStart()+":"+it.getRunLimit()+" "+it.getRunStart(keys)+":"+it.getRunLimit(keys)
                +" "+it.getRunStart(KEY)+":"+it.getRunLimit(KEY));
        }
        AttributedCharacterIterator copy = (AttributedCharacterIterator)it.clone();
        copy.setIndex(2);
        System.out.println((copy.getAttributes().get(KEY)==TOKEN)+" "+it.getIndex()+" "+it.getAttributes().size());
        m = new MessageFormat("{0}{0}/{1}", Locale.US);
        m.setFormatByArgumentIndex(0, f);
        m.setFormatByArgumentIndex(1, f);
        it = m.formatToCharacterIterator(new Object[]{"same", "annotation"});
        it.setIndex(2);
        System.out.println(it.getRunStart()+":"+it.getRunLimit()+" "+it.getRunStart(KEY)+":"+it.getRunLimit(KEY));
        it.setIndex(5);
        System.out.println((((Annotation)it.getAttribute(KEY)).getValue()==TOKEN)+" "+it.getAttribute(INT));
    }
}
