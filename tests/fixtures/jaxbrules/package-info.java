@XmlJavaTypeAdapters({
    @XmlJavaTypeAdapter(type = JaxbRulesProbe.Token.class, value = JaxbRulesProbe.PackageToken.class),
    @XmlJavaTypeAdapter(type = JaxbRulesProbe.Id.class, value = JaxbRulesProbe.IdAdapter.class)
})
package jaxbrules;

import jakarta.xml.bind.annotation.adapters.XmlJavaTypeAdapter;
import jakarta.xml.bind.annotation.adapters.XmlJavaTypeAdapters;
