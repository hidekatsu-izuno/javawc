import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonArrayBuilder;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.JsonObjectBuilder;
import jakarta.json.JsonReader;
import jakarta.json.JsonWriter;
import java.io.ByteArrayOutputStream;
import java.io.StringReader;
import java.math.BigDecimal;
import java.math.BigInteger;

public final class JsonNumberPrecisionProbe {
    private interface Operation {
        Object invoke();
    }

    private static void reject(String name, Operation operation) {
        try {
            operation.invoke();
            throw new AssertionError(name);
        } catch (ArithmeticException | IndexOutOfBoundsException | NullPointerException error) {
            System.out.println(name + "=" + error.getClass().getSimpleName());
        }
    }

    private static void number(String name, JsonNumber number) {
        BigDecimal decimal = number.bigDecimalValue();
        System.out.println(name + "=" + decimal + ":" + decimal.scale() + ":" + decimal.precision()
                + ":" + number.bigIntegerValue() + ":" + number.isIntegral());
    }

    public static void main(String[] args) throws Exception {
        BigInteger integer = new BigInteger("184467440737095516161234567890123456789012345678901");
        BigDecimal decimal = new BigDecimal("-9123456789012345678901234567890.0100");
        BigDecimal scaledZero = new BigDecimal("0.0000");
        BigDecimal exponent = new BigDecimal("6.2300E+28");
        JsonNumber integerValue = Json.createValue(integer);
        JsonNumber decimalValue = Json.createValue(decimal);
        number("integer", integerValue);
        number("decimal", decimalValue);
        System.out.println("exact integer=" + integerValue.bigIntegerValueExact().equals(integer));
        reject("fractional decimal", () -> decimalValue.bigIntegerValueExact());
        number("scaled zero", Json.createValue(scaledZero));
        System.out.println("exact exponent=" + Json.createValue(exponent).bigIntegerValueExact());

        JsonObject object = Json.createObjectBuilder().add("huge", integer).add("amount", decimal)
                .add("zero", scaledZero).build();
        JsonArray array = Json.createArrayBuilder().add(integer).add(decimal).add(1, exponent)
                .add(0, integer.negate()).set(1, scaledZero).set(2, integer).build();
        System.out.println("object=" + object);
        System.out.println("array=" + array);
        number("edited element", array.getJsonNumber(2));

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (JsonWriter writer = Json.createWriter(bytes)) {
            writer.writeObject(object);
        }
        System.out.println("writer=" + bytes.toString("UTF-8"));
        try (JsonReader reader = Json.createReader(new StringReader(
                "{\"exponent\":1.2300e+02,\"huge\":1234567890123456789012345678901234567890,\"tiny\":-2.500e-41}"))) {
            JsonObject parsed = reader.readObject();
            JsonNumber parsedExponent = parsed.getJsonNumber("exponent");
            number("parsed exponent", parsedExponent);
            System.out.println("parsed exact exponent=" + parsedExponent.bigIntegerValueExact());
            number("parsed huge", parsed.getJsonNumber("huge"));
            number("parsed tiny", parsed.getJsonNumber("tiny"));
        }

        JsonObjectBuilder objectBuilder = Json.createObjectBuilder();
        JsonArrayBuilder arrayBuilder = Json.createArrayBuilder().add(decimal);
        reject("null integer", () -> Json.createValue((BigInteger) null));
        reject("null decimal", () -> Json.createValue((BigDecimal) null));
        reject("null member value", () -> objectBuilder.add("key", (BigDecimal) null));
        reject("null member name", () -> objectBuilder.add(null, integer));
        reject("null element", () -> arrayBuilder.add((BigInteger) null));
        reject("invalid insert", () -> arrayBuilder.add(2, integer));
        reject("invalid replace", () -> arrayBuilder.set(1, decimal));
        System.out.println("after invalid=" + objectBuilder.build() + ":" + arrayBuilder.build());
    }
}
