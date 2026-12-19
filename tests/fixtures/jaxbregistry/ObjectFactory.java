package jaxbregistry;

import jakarta.xml.bind.annotation.XmlRegistry;
import jakarta.xml.bind.annotation.XmlRootElement;

@XmlRegistry
public class ObjectFactory {
    @XmlRootElement(name = "entry")
    public static class Entry {
        public int number;
    }

    public Entry createEntry() {
        return new Entry();
    }
}
