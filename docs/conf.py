"""Configuración de Sphinx para la documentación de ORVITAL."""

project = "ORVITAL"
author = "Equipo ORVITAL"
language = "es"

extensions = [
    "myst_parser",
    "sphinx_needs",
]

source_suffix = {".rst": "restructuredtext", ".md": "markdown"}
exclude_patterns = ["_build", "requirements.txt"]

html_theme = "furo"
html_title = "ORVITAL — Documentación de ingeniería"

# --- sphinx-needs: tipos de objeto trazables ---------------------------------
needs_types = [
    {"directive": "req", "title": "Requisito", "prefix": "ORV-", "color": "#BFD8D2", "style": "node"},
    {"directive": "hz", "title": "Peligro", "prefix": "HZ-", "color": "#F4B6B6", "style": "node"},
    {"directive": "test", "title": "Caso de prueba", "prefix": "TC-", "color": "#DCB239", "style": "node"},
    {"directive": "adr", "title": "Decisión de arquitectura", "prefix": "ADR-", "color": "#C7CEEA", "style": "node"},
]
needs_id_required = True
needs_id_regex = r"^[A-Z]{2,4}-[A-Z0-9-]+$"
needs_extra_options = ["verification", "rationale", "source", "sw_class"]
needs_extra_links = [
    {"option": "verifies", "incoming": "verificado por", "outgoing": "verifica"},
    {"option": "mitigates", "incoming": "mitigado por", "outgoing": "mitiga"},
    {"option": "derives", "incoming": "derivado en", "outgoing": "deriva de"},
]
# Errores de enlaces rotos hacen fallar el build (-W en CI).
needs_warnings = {
    "req_sin_verificacion": "type == 'req' and not verification",
}
