import jakarta.validation.*;
import jakarta.validation.constraints.*;

public class ValidationEmailProbe {
    @Email String address;
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v = factory.getValidator();
            String segment = "a".repeat(63);
            String prefix = (segment+".").repeat(3);
            for (String domain : new String[]{"example.org", "host", "_host", "a_b.com", "a+b.net",
                    "a!b", "a~b", "-a", "a-", "a..b", "a.", "127.0.0.1", "[127.0.0.1]", "[001.002.003.004]",
                    "[255.255.255.255]", "[256.2.3.4]", "[999.999.999.999]", "[1.2.3]", "[::1]",
                    "[IPv6:::1]", "[ipv6:2001:db8::1]", "[IPv6:1:2:3:4:5:6:7:8]", "[IPv6:1:2:3:4:5:6:7]",
                    "[IPv6:::ffff:192.0.2.128]", "[IPv6:2001::1::2]", "[IPv6:fe80::1%eth0]",
                    "例え.テスト", "例え。テスト", "é".repeat(57), "é".repeat(58), "ß".repeat(32),
                    "\u00ad", "😀.org", prefix+segment, prefix+segment+".a", prefix+"é".repeat(57)}) {
                System.out.println(domain+" "+v.validateValue(ValidationEmailProbe.class,"address","me@"+domain).size());
            }
        }
    }
}
