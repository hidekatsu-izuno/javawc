import java.text.FieldPosition;
import java.text.Format;
import java.text.MessageFormat;
import java.text.ParseException;
import java.text.ParsePosition;
import java.util.Locale;

public final class MessageFormatProbe {
    private static final class Counter {
        int calls;

        @Override public String toString() {
            return "call" + ++calls;
        }
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        System.out.println(MessageFormat.format("'{0}' ''{1}'' {0} {0} {4}", new Counter(), null));
        System.out.println(MessageFormat.format("'{0}", "ignored"));
        System.out.println(MessageFormat.format("prefix {2}", (Object[]) null));
        String unpaired = MessageFormat.format("\ud800{0}\udfff", "💬");
        System.out.println(unpaired.length() + " " + (int) unpaired.charAt(0) + " " + (int) unpaired.charAt(3));
        System.out.println(MessageFormat.format("{0}|{1}|{2}", Long.MAX_VALUE, 1234.5, Double.NaN));
        System.out.println(MessageFormat.format("{0}", 1.0e24));

        MessageFormat numbers = new MessageFormat("{0,number,currency}|{1,number,percent}|{2,number,integer}|{3,number,000.00;[000.00]}", Locale.FRANCE);
        System.out.println(numbers.format(new Object[] {1234.5, 0.25, 1234.6, -12.5}));
        numbers.setLocale(Locale.GERMANY);
        System.out.println(numbers.format(new Object[] {1234.5, 0.25, 1234.6, -12.5}));
        numbers.applyPattern("{0, NUMber, integer} {1}");
        System.out.println(numbers.toPattern());
        System.out.println(numbers.format(new Object[] {1234.6, 1234.5}));
        Format cloned = (Format) numbers.clone();
        numbers.applyPattern("{0}");
        System.out.println(cloned.format(new Object[] {4356, "copy"}));

        MessageFormat choices = new MessageFormat("{0,choice,0#none|1#one|1<{0,number,integer} files}", Locale.US);
        for (int files : new int[] {0, 1, 1234}) System.out.println(choices.format(new Object[] {files}));
        MessageFormat parse = new MessageFormat("start={2};first={0};last={0}!", Locale.US);
        ParsePosition position = new ParsePosition(2);
        Object[] result = parse.parse("xxstart=a;first=b;last=c!trailing", position);
        System.out.println(result.length + " " + result[0] + " " + result[1] + " " + result[2] + " " + position);
        parse.applyPattern("x={0,number};{1}");
        Object[] parsedNumber = parse.parse("x=1,234.5;tail");
        System.out.println(parsedNumber[0].getClass().getName() + " " + parsedNumber[0] + " " + parsedNumber[1]);
        System.out.println(choices.parse("one")[0]);
        MessageFormat scientific = new MessageFormat("{0,number,0.00E0}");
        System.out.println(scientific.format(new Object[] {1234.0}) + " " + scientific.parse("1.23E3")[0]);
        try {
            parse.parse("broken");
        } catch (ParseException failure) {
            System.out.println(failure.getMessage() + " " + failure.getErrorOffset());
        }
        position = new ParsePosition(1);
        System.out.println((parse.parse("xx", position) == null) + " " + position.getIndex() + " " + position.getErrorIndex());
        StringBuffer buffer = new StringBuffer("prefix ");
        System.out.println(parse.format(new Object[] {12, "end"}, buffer, new FieldPosition(0)) == buffer);
        System.out.println(buffer);
        FieldPosition field = new FieldPosition(MessageFormat.Field.ARGUMENT);
        System.out.println(parse.format(new Object[] {12, "end"}, new StringBuffer("prefix "), field));
        System.out.println(field);
        System.out.println(field.getFieldAttribute() == MessageFormat.Field.ARGUMENT);
        invalid("missing {0");
        invalid("{bad}");
        invalid("{-1}");
        invalid("{0,unknown}");
    }

    private static void invalid(String pattern) {
        try {
            new MessageFormat(pattern);
        } catch (IllegalArgumentException invalid) {
            System.out.println(invalid.getMessage());
        }
    }
}
