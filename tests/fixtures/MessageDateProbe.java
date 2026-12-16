import java.text.MessageFormat;
import java.text.ParsePosition;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public class MessageDateProbe {
    private static void parse(MessageFormat fmt, String input) {
        ParsePosition pos = new ParsePosition(2);
        Object[] result = fmt.parse(">>" + input + "!", pos);
        System.out.print(pos.getIndex() + "/" + pos.getErrorIndex());
        if (result != null) {
            for (Object value : result) {
                System.out.print(" " + ((Date) value).getTime());
            }
        }
        System.out.println();
    }

    public static void main(String[] args) {
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        Date date = new Date(1709210096789L);
        Locale.setDefault(Locale.US);
        Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
        System.out.println(new MessageFormat("{0,date,full}").format(new Object[]{date}));
        for (String pattern : new String[]{"{0,time,long}", "{0,time,full}"}) {
            MessageFormat time = new MessageFormat(pattern, Locale.US);
            String text = time.format(new Object[]{date});
            System.out.println(time.toPattern() + " " + text);
            parse(time, text);
        }
        for (Locale locale : new Locale[]{Locale.US, Locale.JAPAN, Locale.FRANCE, Locale.GERMANY}) {
            for (String pattern : new String[]{
                    "{0,date} / {1,time,medium}",
                    "{0,date,short} / {1,time,short}",
                    "{0,date,long} / {1,time,HH:mm:ss.SSS}",
                    "{0,date,full} / {1,time,HH:mm}",
                    "X{0,date,yyyy-MM-dd'T'HH:mm:ss.SSSXXX}"}) {
                MessageFormat fmt = new MessageFormat(pattern, locale);
                String text = fmt.format(new Object[]{date, date.getTime()});
                System.out.println(locale + " " + fmt.toPattern() + " " + text);
                parse(fmt, text);
                parse(fmt, "X?");
            }
        }
        MessageFormat fmt = new MessageFormat("{0} / {0,date,yyyy-MM-dd HH:mm}", Locale.US);
        System.out.println(fmt.format(new Object[]{date}));
        TimeZone.setDefault(TimeZone.getTimeZone("Asia/Tokyo"));
        fmt.setLocale(Locale.JAPAN);
        System.out.println(fmt.format(new Object[]{date}));
        System.out.println(fmt.format(new Object[]{null}));
        java.text.DateFormat saved = (java.text.DateFormat)fmt.getFormats()[1];
        System.out.println(saved.getTimeZone().getID() + " " + saved.format(date));
        MessageFormat clone = (MessageFormat)fmt.clone();
        ((java.text.DateFormat)clone.getFormats()[1]).setTimeZone(TimeZone.getDefault());
        System.out.println(clone.format(new Object[]{date}));
        System.out.println(fmt.format(new Object[]{date}));
        try {
            new MessageFormat("{0,time}", Locale.US).format(new Object[]{"bad"});
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        try {
            new MessageFormat("{0,date,yyyy-q}", Locale.US);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
    }
}
