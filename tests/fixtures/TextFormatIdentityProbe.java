import java.text.*;
import java.util.Locale;

public class TextFormatIdentityProbe {
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        ChoiceFormat choice = new ChoiceFormat("0#no|1#yes");
        System.out.print(choice);
        ChoiceFormat relations = new ChoiceFormat("0#x<y|1≤a#b|2<c≤d|4#''#'|'end");
        System.out.print(relations);
        for (int i = 0; i <= 4; ++i) System.out.println(relations.format(i));
        System.out.println(relations.equals(new ChoiceFormat(relations.toPattern())));
        relations.applyPattern("1|2#combined");
        for (String bad : new String[]{" xyz #bad", "1.2.3#bad", " #bad"}) {
            try {
                relations.applyPattern(bad);
            } catch (NumberFormatException expected) {
                System.out.println(expected.getMessage());
            }
        }
        try {
            relations.applyPattern("0#ok|#missing");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        System.out.print(relations);
        try {
            choice.setStrict(true);
        } catch (UnsupportedOperationException e) {
            System.out.println(e.getMessage());
        }
        try {
            choice.isStrict();
        } catch (UnsupportedOperationException e) {
            System.out.println(e.getMessage());
        }
        ListFormat list = ListFormat.getInstance(Locale.US, ListFormat.Type.STANDARD, ListFormat.Style.FULL);
        System.out.print(list);
        MessageFormat message = new MessageFormat("A{0} B{1}!", Locale.US);
        System.out.print(message);
        MessageFormat copy = (MessageFormat) message.clone();
        System.out.println(message.equals(copy) + "/" + message.hashCode() + "/" + copy.hashCode());
        System.out.println(message.equals(new MessageFormat("A{1} B{0}!", Locale.US)));
        System.out.println(message.equals(new MessageFormat("A{0} B{1}!", Locale.UK)));
        copy.setFormat(0, choice);
        System.out.println(message.equals(copy));
        message.setFormat(0, new ChoiceFormat("0#no|1#yes"));
        System.out.println(message.equals(copy));
        System.out.print(message);
        MessageFormat withoutLocale = new MessageFormat("x{0}", null);
        System.out.print(withoutLocale);
        System.out.println(withoutLocale.equals(new MessageFormat("x{0}", null)));
        String rules = "< a,A < b < c < ch < d < z & b < x";
        RuleBasedCollator collator = new RuleBasedCollator(rules);
        System.out.println(collator.getRules());
        System.out.println(collator.getDecomposition() + "/" + collator.getStrength());
        System.out.println(collator.equals(new RuleBasedCollator(rules)));
        System.out.println(collator.hashCode() == rules.hashCode());
        System.out.println(collator.compare("a", "A") + "/" + collator.compare("x", "c"));
        System.out.println(collator.getCollationKey("ch").compareTo(collator.getCollationKey("d")));
        collator.setStrength(Collator.PRIMARY);
        System.out.println(collator.compare("a", "A"));
        CollationElementIterator cursor = collator.getCollationElementIterator("chx");
        System.out.println(cursor.next() + "/" + cursor.getOffset() + "/" + cursor.next());
        for (String invalid : new String[]{"", "abc", "< a <"}) {
            try {
                new RuleBasedCollator(invalid);
            } catch (ParseException e) {
                System.out.println(e.getErrorOffset());
            }
        }
    }
}
