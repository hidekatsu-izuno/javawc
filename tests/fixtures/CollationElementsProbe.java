import java.text.CollationElementIterator;
import java.text.Collator;
import java.text.RuleBasedCollator;
import java.text.StringCharacterIterator;
import java.util.Locale;

public class CollationElementsProbe {
    private static void show(CollationElementIterator it, int order) {
        System.out.println(it.getOffset() + ":" + order + ":"
                + CollationElementIterator.primaryOrder(order) + "/"
                + CollationElementIterator.secondaryOrder(order) + "/"
                + CollationElementIterator.tertiaryOrder(order) + ":"
                + it.getMaxExpansion(order));
    }

    private static void forward(CollationElementIterator it) {
        int order;
        while ((order = it.next()) != CollationElementIterator.NULLORDER) show(it, order);
        System.out.println("end=" + it.getOffset());
    }

    public static void main(String[] args) {
        RuleBasedCollator collator = (RuleBasedCollator) Collator.getInstance(Locale.US);
        CollationElementIterator it = collator.getCollationElementIterator("Abc");
        forward(it);
        int prev;
        while ((prev = it.previous()) != CollationElementIterator.NULLORDER) show(it, prev);
        it.setOffset(1);
        show(it, it.next());
        it.reset();
        collator.setStrength(Collator.PRIMARY);
        show(it, it.next());
        collator.setStrength(Collator.TERTIARY);
        collator.setDecomposition(Collator.NO_DECOMPOSITION);
        it.setText("æßA🙂");
        forward(it);
        while ((prev = it.previous()) != CollationElementIterator.NULLORDER) show(it, prev);
        collator.setDecomposition(Collator.CANONICAL_DECOMPOSITION);
        it.setText("Éx");
        forward(it);
        StringCharacterIterator chars = new StringCharacterIterator("Hello");
        forward(collator.getCollationElementIterator(chars));
        System.out.println("cloned=" + chars.getIndex());
        it.setText(chars);
        System.out.println("before=" + chars.getIndex());
        forward(it);
        forward(collator.getCollationElementIterator(chars));
        System.out.println("source=" + chars.getIndex());
        it.reset();
        System.out.println("reset=" + chars.getIndex());
        it.setText("");
        show(it, it.next());
        show(it, it.previous());
        it.setText("abc");
        try {
            it.setOffset(4);
        } catch (IllegalArgumentException expected) {
            System.out.println("out of range");
        }
    }
}
