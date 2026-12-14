import java.math.BigDecimal;
import javax.xml.datatype.DatatypeFactory;
import javax.xml.datatype.XMLGregorianCalendar;

public class XmlDatatypePrecisionProbe {
    public static void main(String[] args) throws Exception {
        DatatypeFactory f = DatatypeFactory.newInstance();
        XMLGregorianCalendar large = f.newXMLGregorianCalendar("-1234567890123456789012-05-06");
        System.out.println(large.getEon() + " " + large.getYear() + " " + large.getEonAndYear());
        System.out.println(large);
        XMLGregorianCalendar c = f.newXMLGregorianCalendar("2024-03-01T00:00:00.500Z");
        c.add(f.newDuration("-PT0.500000000001S"));
        System.out.println(c.toXMLFormat());
        c.add(f.newDuration("PT0.000000000001S"));
        System.out.println(c.toXMLFormat());
        System.out.println(f.newDuration("P1Y").multiply(new BigDecimal("0.5")));
        System.out.println(f.newDuration("PT1M45S").multiply(new BigDecimal("1.50")));
        System.out.println(f.newDuration("PT24H").multiply(2));
        System.out.println(f.newDuration("P1D").add(f.newDuration("PT24H")));
        System.out.println(f.newDuration("PT24H").subtract(f.newDuration("PT1S")));
        try { f.newDuration("P1M").multiply(new BigDecimal("0.5")); }
        catch (IllegalStateException e) { System.out.println("fractional month"); }
    }
}
