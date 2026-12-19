import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.JAXBElement;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlElement;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.annotation.XmlSeeAlso;
import jakarta.xml.bind.annotation.XmlType;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.List;
import javax.xml.stream.XMLInputFactory;

public class JaxbSubtypeProbe {
    @XmlRootElement(name = "pet")
    @XmlSeeAlso({ Cat.class, Dog.class })
    public static abstract class Pet {
        @XmlAttribute public String name;
    }
    @XmlType(name = "companion", namespace = "urn:cats")
    public static class Cat extends Pet {
        public int lives;
    }
    @XmlType(name = "companion", namespace = "urn:dogs")
    public static class Dog extends Pet {
        public String breed;
    }
    @XmlRootElement
    public static class Family {
        @XmlElement(name = "animal")
        public List<Pet> pets;
    }

    @XmlRootElement
    public static class Base {
        public String value;
    }
    @XmlType(name = "extension")
    public static class Extension extends Base {
        @XmlAttribute public int n;
    }

    static void show(Pet pet) {
        if (pet instanceof Cat cat) System.out.println("cat/" + cat.name + "/" + cat.lives);
        else if (pet instanceof Dog dog) System.out.println("dog/" + dog.name + "/" + dog.breed);
        else throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Family.class);
        var reader = context.createUnmarshaller();
        var writer = context.createMarshaller();
        Cat cat = new Cat();
        cat.name = "Tora";
        cat.lives = 9;
        Dog dog = new Dog();
        dog.name = "Max";
        dog.breed = "terrier";
        Family f = new Family();
        f.pets = List.of(cat, dog);
        StringWriter out = new StringWriter();
        writer.marshal(f, out);
        String xml = out.toString();
        System.out.println(xml.contains("urn:cats") && xml.contains("urn:dogs") && xml.contains("companion"));
        Family copy = (Family) reader.unmarshal(new StringReader(xml));
        for (Pet p : copy.pets) show(p);

        String start = " xmlns:i='http://www.w3.org/2001/XMLSchema-instance' ";
        String single = "<pet" + start + "xmlns:p='urn:cats' i:type='p:companion' name='Leo'><lives>5</lives></pet>";
        show((Pet) reader.unmarshal(new StringReader(single)));
        var stream = XMLInputFactory.newFactory().createXMLStreamReader(new StringReader(single));
        JAXBElement<Pet> typed = reader.unmarshal(stream, Pet.class);
        System.out.println((typed.getDeclaredType() == Pet.class) + "/" + typed.isTypeSubstituted());
        show(typed.getValue());
        stream.close();
        Family external = (Family) reader.unmarshal(new StringReader(
                "<family" + start + "xmlns:p='urn:dogs'><animal i:type='p:companion' name='Rex'>"
                + "<breed>collie</breed></animal></family>"));
        show(external.pets.get(0));

        String base = "<base" + start + "i:type='extension' n='4'><value>x</value></base>";
        Base plain = (Base) JAXBContext.newInstance(Base.class).createUnmarshaller()
                .unmarshal(new StringReader(base));
        System.out.println((plain.getClass() == Base.class) + "/" + plain.value);
        Extension ext = (Extension) JAXBContext.newInstance(Base.class, Extension.class)
                .createUnmarshaller().unmarshal(new StringReader(base));
        System.out.println(ext.n + "/" + ext.value);
    }
}
