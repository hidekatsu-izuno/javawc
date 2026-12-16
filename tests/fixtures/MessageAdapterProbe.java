import java.text.*;
import java.time.LocalDate;
import java.time.temporal.ChronoField;
import java.time.temporal.TemporalAccessor;
import java.util.*;

public class MessageAdapterProbe {
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        var m = new MessageFormat("{0,list,or} : {1,ISO_LOCAL_DATE} : {2,number,compact_short}");
        Object[] values = {List.of("red", "blue"), LocalDate.of(2024, 2, 29), 12000};
        System.out.println(m.format(values));
        Format[] formats = m.getFormatsByArgumentIndex();
        for (int i = 0; i < formats.length; i++) {
            System.out.println(formats[i].getClass().getName());
            System.out.println(formats[i].format(values[i]));
            System.out.println(formats[i] == m.getFormats()[i]);
        }
        System.out.println(m.toPattern());
        System.out.println(m.format(values));
        var pos = new ParsePosition(1);
        var date = (TemporalAccessor)formats[1].parseObject(":2024-02-29...", pos);
        System.out.println(date.getLong(ChronoField.EPOCH_DAY) + " " + pos.getIndex());
        pos.setIndex(0);
        System.out.println(formats[0].parseObject("a or b", pos));
        System.out.println(pos.getIndex());
        var other = new MessageFormat("{1} {0}");
        other.setFormatsByArgumentIndex(formats);
        System.out.println(other.toPattern());
        System.out.println(other.format(values));
    }
}
