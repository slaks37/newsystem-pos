"""Generate Python types and methods from the repository OpenAPI contract."""

import argparse
import json
import keyword
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
CONTRACT = HERE.parents[1] / "contracts" / "openapi.yaml"
PACKAGE = HERE / "src" / "newsystem_pos"
BANNER = "# Generated from contracts/openapi.yaml by sdk/python/generate_contract.py.\n"
PRIMITIVES = {
    "string": "str",
    "integer": "int",
    "number": "float",
    "boolean": "bool",
    "null": "None",
}
# Operations whose Worker implementation recognizes a stable idempotency key.
REPLAY_SAFE_MUTATIONS = {
    "createProduct", "adjustStock", "commitCashSale", "refundSale", "openCashierShift",
    "recordCashierMovement", "closeCashierShift", "approveCashierShift", "startStocktake",
    "saveStocktake", "applyStocktake", "cancelStocktake", "createSupplier", "updateSupplier",
    "createPurchase", "approvePurchase", "cancelPurchase", "receivePurchase", "createExpense",
    "reverseExpense", "recordSupplierPayment", "reverseSupplierPayment",
}


def ref_name(schema):
    ref = schema["$ref"]
    if not ref.startswith("#/components/schemas/"):
        raise ValueError(f"Unsupported schema reference {ref}")
    return ref.rsplit("/", 1)[1]


def type_of(schema, prefix="", forward=False):
    if "$ref" in schema:
        name = prefix + ref_name(schema)
        return repr(name) if forward else name
    for key in ("anyOf", "oneOf"):
        if key in schema:
            return union(type_of(item, prefix, forward) for item in schema[key])
    if "const" in schema:
        return f"Literal[{schema['const']!r}]"
    if "enum" in schema:
        return "Literal[" + ", ".join(repr(value) for value in schema["enum"]) + "]"
    kind = schema.get("type")
    if isinstance(kind, list):
        return union(type_of({**schema, "type": value}, prefix, forward) for value in kind)
    if kind == "array":
        return f"list[{type_of(schema.get('items', {}), prefix, forward)}]"
    if kind == "object":
        nested = schema.get("additionalProperties")
        value = type_of(nested, prefix, forward) if isinstance(nested, dict) else "Any"
        return f"dict[str, {value}]"
    return PRIMITIVES.get(kind, "Any")


def union(types):
    items = list(dict.fromkeys(types))
    return items[0] if len(items) == 1 else "Union[" + ", ".join(items) + "]"


def properties(schema, components):
    columns = {}
    required = set()
    for child in schema.get("allOf", []):
        if "$ref" in child:
            child = components[ref_name(child)]
        merged, needed = properties(child, components)
        columns.update(merged)
        required.update(needed)
    columns.update(schema.get("properties", {}))
    required.update(schema.get("required", ()))
    return columns, required


def typed_dict(name, attrs, required):
    header = f"{name} = TypedDict({name!r}, {{"
    fields = []
    for prop, schema in attrs.items():
        value_type = type_of(schema, forward=True)
        annotation = value_type if prop in required else f"NotRequired[{value_type}]"
        fields.append(f"    {prop!r}: {annotation},")
    return "\n".join([header, *fields, "})", ""])


def generate_models(components):
    lines = [BANNER, "from typing import Any, Literal, NotRequired, TypedDict, Union", ""]
    for name, schema in components.items():
        attrs, required = properties(schema, components)
        if attrs:
            lines.append(typed_dict(name, attrs, required))
        elif (variants := schema.get("oneOf")) and all("properties" in variant for variant in variants):
            names = []
            for number, variant in enumerate(variants, 1):
                variant_name = f"{name}{number}"
                attrs, required = properties(variant, components)
                lines.append(typed_dict(variant_name, attrs, required))
                names.append(variant_name)
            lines.append(f"{name} = {union(names)}\n")
        else:
            lines.append(f"{name} = {type_of(schema, forward=True)}\n")
    return "\n".join(lines)


def python_name(text):
    name = re.sub(r"(?<!^)(?=[A-Z])", "_", text).lower()
    return name + "_" if keyword.iskeyword(name) else name


def render_operation(path, method, operation):
    if not path.startswith("/api/v1/") or path.startswith("/api/v1/platform/"):
        raise ValueError(f"Private or unsupported operation {path}")
    identity = operation["operationId"]
    name = python_name(identity)
    parts = ["self"]
    query = []
    optional = []
    for param in operation.get("parameters", []):
        wire = param["name"]
        argument = python_name(wire)
        annotation = type_of(param["schema"], "m.")
        if param["in"] == "path":
            parts.append(f"{argument}: {annotation}")
            path = path.replace("{" + wire + "}", "{path_segment(" + argument + ")}")
        elif param["in"] == "query":
            query.append(f"{wire!r}: {argument}")
            if param.get("required"):
                optional.append(f"{argument}: {annotation}")
            else:
                optional.append(f"{argument}: Union[{annotation}, None] = None")
        else:
            raise ValueError(f"Unsupported parameter {identity}.{wire}")

    fields = []
    content = operation.get("requestBody", {}).get("content", {})
    if content:
        (content_type, body), = content.items()
        parts.append(f"body: {type_of(body['schema'], 'm.')}")
        fields.append("body=body")
        if content_type == "application/x-www-form-urlencoded":
            fields.append("form=True")
        elif content_type != "application/json":
            raise ValueError(f"Unsupported content type {content_type}")
    if optional:
        parts.extend(["*", *optional])
    if query:
        fields.append("query={" + ", ".join(query) + "}")
    if operation.get("security"):
        fields.append("authenticated=True")
    if identity in REPLAY_SAFE_MUTATIONS:
        if not content:
            raise ValueError(f"Replay-safe method is missing a body: {identity}")
        fields.append("idempotent=True")

    _, success = next((code, value) for code, value in operation["responses"].items() if code.startswith("2"))
    body_type, result = next(iter(success["content"].items()))
    result_type = type_of(result["schema"], "m.")
    if body_type.startswith("text/"):
        fields.append("text=True")
    elif body_type != "application/json":
        raise ValueError(f"Unsupported response type {body_type}")
    url = repr(path) if "{" not in path else "f" + repr(path)
    args = "".join(f", {attr}" for attr in fields)
    if len(", ".join(parts)) > 75:
        parameters = "\n        " + ",\n        ".join(parts) + ",\n    "
    else:
        parameters = ", ".join(parts)
    return (
        f"    def {name}({parameters}) -> ApiResponse[{result_type}]:\n"
        f"        {operation.get('summary', name)!r}\n"
        f"        return self._request({method.upper()!r}, {url}{args})\n"
    )


def generate_methods(paths):
    lines = [
        BANNER,
        "from __future__ import annotations",
        "",
        "from typing import Any, Literal, Union",
        "",
        "from . import models as m",
        "from ._transport import ApiResponse, Transport, path_segment",
        "",
        "",
        "class MerchantClient(Transport):",
        '    """Methods generated from the merchant OpenAPI contract."""',
        "",
    ]
    seen = set()
    for path, operations in paths.items():
        for method, operation in operations.items():
            name = python_name(operation["operationId"])
            if name in seen:
                raise ValueError(f"Duplicate method name {name}")
            seen.add(name)
            lines.append(render_operation(path, method, operation))
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="Fail if the generated SDK has drifted")
    args = parser.parse_args()
    contract = json.loads(CONTRACT.read_text())
    files = {
        PACKAGE / "models.py": generate_models(contract["components"]["schemas"]),
        PACKAGE / "_merchant.py": generate_methods(contract["paths"]),
    }
    for path, expected in files.items():
        if args.check:
            if not path.exists() or path.read_text() != expected:
                raise SystemExit(f"Generated contract is stale: {path.relative_to(HERE)}")
        else:
            path.write_text(expected)


if __name__ == "__main__":
    main()
