import java.math.BigDecimal;
import java.math.BigInteger;
import javax.xml.datatype.DatatypeConstants;
import javax.xml.datatype.DatatypeFactory;
import javax.xml.datatype.Duration;
import javax.xml.datatype.XMLGregorianCalendar;

public class XmlDatatypeProbe {
    public static void main(String[] args) throws Exception {
        DatatypeFactory f = DatatypeFactory.newInstance();
        XMLGregorianCalendar c = f.newXMLGregorianCalendar("2024-02-29T01:02:03.040+05:30");
        System.out.println(c + " " + c.isValid() + " " + c.getTimezone() + " " + c.getMillisecond());
        System.out.println(c.getEon() + " " + c.getEonAndYear() + " " + c.getFractionalSecond());
        System.out.println(c.getXMLSchemaType().equals(DatatypeConstants.DATETIME));
        XMLGregorianCalendar utc = c.normalize();
        System.out.println(utc + " " + c.compare(utc) + " " + utc.equals(c) + " " + (c.hashCode() == utc.hashCode()));
        XMLGregorianCalendar copy = (XMLGregorianCalendar)c.clone();
        copy.add(f.newDuration("P1Y"));
        System.out.println(copy);
        c.clear();
        System.out.println(c.getYear() == DatatypeConstants.FIELD_UNDEFINED);
        c.reset();
        System.out.println(c.toXMLFormat());
        c.setTime(19, 3, 5, new BigDecimal("0.050"));
        c.setTimezone(0);
        System.out.println(c);
        System.out.println(f.newXMLGregorianCalendarDate(2000, 2, 29, -90));
        System.out.println(f.newXMLGregorianCalendarTime(12, 59, 59, 321, 0));
        System.out.println(f.newXMLGregorianCalendar(BigInteger.valueOf(1984), 5, 3, 20, 0, 0, null, 60));
        for (String s : new String[]{"--02-29", "---07", "1999-12", "2020", "--08", "14:09:00Z", "1999-12-31T24:00:00Z"}) {
            XMLGregorianCalendar item = f.newXMLGregorianCalendar(s);
            System.out.println(item.getXMLSchemaType().getLocalPart() + " " + item);
        }
        Duration d = f.newDuration("-P1Y2M3DT4H5M6.700S");
        System.out.println(d + " " + d.getXMLSchemaType() + " " + d.getSign() + " " + d.getSeconds());
        System.out.println(d.getField(DatatypeConstants.SECONDS) + " " + d.getField(DatatypeConstants.MONTHS));
        System.out.println(DatatypeConstants.DAYS + " " + DatatypeConstants.DAYS.getId() + " " + d.isSet(DatatypeConstants.DAYS));
        System.out.println(d.negate() + " " + d.multiply(2));
        System.out.println(f.newDuration(1234567) + " " + f.newDurationDayTime(100));
        System.out.println(f.newDurationYearMonth(true, 2, 15) + " " + f.newDurationDayTime(true, 1, 2, 3, 4));
        Duration a = f.newDuration("P1D"), b = f.newDuration("PT24H");
        System.out.println(a.equals(b) + " " + (a.hashCode() == b.hashCode()) + " " + a.compare(f.newDuration("P1M")));
        System.out.println(a.add(f.newDuration("P2D")) + " " + b.subtract(f.newDuration("PT2H")));
        System.out.println(f.newDuration("P1M").compare(f.newDuration("P30D")));
        try { f.newXMLGregorianCalendar("2023-02-29"); }
        catch (IllegalArgumentException e) { System.out.println("invalid date"); }
        try { f.newDuration("P"); }
        catch (IllegalArgumentException e) { System.out.println("invalid duration"); }
        try { a.getXMLSchemaType(); }
        catch (IllegalStateException e) { System.out.println("undefined duration type"); }
    }
}
